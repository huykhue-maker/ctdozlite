//! Synthetic composer transitions, driven through the production UI event queue.
use super::*;
use std::process::Command;

fn isolated(test: impl FnOnce(&mut ZaloGuiApp, &egui::Context)) {
    // UI initialization owns process-global account state and relative profile paths.
    const CHILD: &str = "NHEVIO_COMPOSER_FIXTURE";
    if std::env::var_os(CHILD).is_none() {
        let profile = tempfile::tempdir().unwrap();
        let output = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                std::thread::current().name().unwrap(),
                "--nocapture",
            ])
            .current_dir(profile.path())
            .env(CHILD, profile.path())
            .output()
            .unwrap();
        assert!(
            output.status.success() && profile.path().join("finished").is_file(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }

    let profile = std::env::current_dir().unwrap();
    assert_eq!(
        profile.canonicalize().unwrap(),
        std::path::PathBuf::from(std::env::var_os(CHILD).unwrap())
            .canonicalize()
            .unwrap()
    );
    assert!(std::fs::read_dir(&profile).unwrap().next().is_none());
    let ctx = egui::Context::default();
    let mut app = ZaloGuiApp::initialize(
        &ctx,
        Session::new(false, false, false).unwrap(),
        false,
        vec![],
        false,
    );
    dispatch(&mut app, &ctx, login("account-a"));
    test(&mut app, &ctx);
    std::fs::write("finished", b"ok").unwrap();
}

fn dispatch(app: &mut ZaloGuiApp, ctx: &egui::Context, event: GuiEvent) {
    app.event_tx.send(event).unwrap();
    app.check_events(ctx);
}

fn login(account: &str) -> GuiEvent {
    GuiEvent::LoginSuccess {
        name: "Test".into(),
        uin: account.into(),
        avatar: None,
    }
}

fn fill(app: &mut ZaloGuiApp) {
    app.input_message = "draft".into();
    app.replying_to = Some(ChatMessage::default());
    app.editing_message = Some(EditingMessage {
        thread_id: "a".into(),
        is_group: false,
        msg_id: "msg".into(),
        msg_ts: 1,
        old_text: "edit".into(),
        draft: "old".into(),
    });
    app.forward_msg = Some(ChatMessage::default());
    app.forward_note = "note".into();
    app.draft_map.insert("a".into(), "parked".into());
    app.unlocked_hidden_threads.insert("a".into());
    app.pending_attachments
        .push(attachments::PendingAttachment {
            path: "synthetic.pdf".into(),
            dims: None,
            thumb: None,
        });
}

fn assert_empty(app: &ZaloGuiApp) {
    assert!(app.input_message.is_empty(), "text survived transition");
    assert!(app.replying_to.is_none(), "reply survived transition");
    assert!(app.editing_message.is_none(), "edit survived transition");
    assert!(app.forward_msg.is_none() && app.forward_note.is_empty());
    assert!(app.draft_map.is_empty() && app.pending_attachments.is_empty());
    assert!(app.unlocked_hidden_threads.is_empty());
}

#[test]
fn refresh_preserves_work_but_fresh_login_clears_it_even_without_selection() {
    isolated(|app, ctx| {
        fill(app);
        app.user_avatar = Some("avatar".into());
        let epoch = crate::account_manager::account_epoch();
        dispatch(app, ctx, login("account-a"));
        assert_eq!(app.input_message, "draft");
        assert!(app.user_avatar.is_some());
        assert!(app.replying_to.is_some() && app.editing_message.is_some());
        assert_eq!(app.pending_attachments.len(), 1);

        dispatch(app, ctx, login("account-b"));
        assert_eq!(app.user_uin, "account-b");
        assert!(app.user_avatar.is_none());
        assert_empty(app);
        // The same thread ID can exist on both accounts.
        app.threads.push(Thread {
            id: "a".into(),
            ..Default::default()
        });
        dispatch(
            app,
            ctx,
            GuiEvent::SendFailed {
                epoch,
                thread_id: "a".into(),
                text: "late".into(),
                error: "offline".into(),
            },
        );
        assert_empty(app);
        dispatch(
            app,
            ctx,
            GuiEvent::SendFailed {
                epoch: crate::account_manager::account_epoch(),
                thread_id: "a".into(),
                text: "current".into(),
                error: "offline".into(),
            },
        );
        assert_eq!(app.input_message, "current");
    });
}

#[test]
fn logout_and_saved_account_switch_close_pending_edits() {
    isolated(|app, ctx| {
        fill(app);
        dispatch(
            app,
            ctx,
            GuiEvent::AccountSwitched {
                name: "Test".into(),
                uin: "account-b".into(),
                avatar: None,
                threads: vec![],
            },
        );
        assert_empty(app);
        fill(app);
        dispatch(app, ctx, GuiEvent::LocalDataWiped);
        assert_empty(app);
        fill(app);
        dispatch(app, ctx, GuiEvent::LoggedOut);
        assert_empty(app);
        dispatch(app, ctx, login("account-c"));
        assert_empty(app);
    });
}

fn populate_threads(app: &mut ZaloGuiApp) {
    app.threads = ["a", "b", "c"]
        .map(|id| Thread {
            id: id.into(),
            is_group: id == "b",
            messages: vec![ChatMessage {
                id: format!("msg-{id}"),
                ..Default::default()
            }],
            ..Default::default()
        })
        .to_vec();
    app.input_message = "first".into();
    app.replying_to = Some(app.threads[0].messages[0].clone());
    app.draft_map.insert("b".into(), "second".into());
    app.select_attachment_draft();
    app.pending_attachments
        .push(attachments::PendingAttachment {
            path: "fixture.pdf".into(),
            dims: None,
            thumb: None,
        });
}

#[test]
fn contacts_restore_the_right_draft_reply_and_files() {
    isolated(|app, _| {
        populate_threads(app);
        let owner = attachments::Owner::new("a", false);
        app.open_contact_conversation("b".into(), true);
        assert_eq!(app.selected_thread_index, 1);
        assert_eq!(app.input_message, "second");
        assert!(app.replying_to.is_none() && app.pending_attachments.is_empty());
        assert!(!app.accept_attachment_result(&owner));
        app.open_contact_conversation("a".into(), false);
        assert_eq!(app.input_message, "first");
        assert_eq!(app.replying_to.as_ref().unwrap().id, "msg-a");
        assert_eq!(app.pending_attachments.len(), 1);

        app.open_contact_conversation("b".into(), false);
        assert_eq!(app.selected_thread_index, 0);
        app.settings.hidden_chat_pin_enabled = true;
        app.settings.hidden_chat_pin_salt = "fixture".into();
        app.settings.hidden_chat_pin_hash = "fixture".into();
        app.threads[1].presentation.hidden = true;
        app.open_contact_conversation("b".into(), true);
        assert!(app.hidden_pin_modal.is_some());
        assert_eq!(app.selected_thread_index, 0);
        assert_eq!(app.input_message, "first");
    });
}

#[test]
fn removing_earlier_row_keeps_selected_owner_and_releases_parked_files() {
    isolated(|app, _| {
        populate_threads(app);
        app.switch_thread_with_draft(1);
        app.input_message = "editing b".into();
        assert!(app.remove_confirmed_thread("a", false));
        assert_eq!(app.threads[app.selected_thread_index].id, "b");
        assert_eq!(app.input_message, "editing b");
        assert_eq!(
            app.attachment_drafts.strip_capacity(),
            attachments::MAX_PENDING_ATTACHMENTS
        );
    });
}

#[test]
fn removing_selection_never_transfers_the_composer_to_its_neighbor() {
    isolated(|app, _| {
        populate_threads(app);
        assert!(app.remove_confirmed_thread("a", false));
        assert_eq!(app.threads[app.selected_thread_index].id, "b");
        assert_eq!(app.input_message, "second");
        assert!(app.replying_to.is_none() && app.pending_attachments.is_empty());
        assert!(app.remove_confirmed_thread("c", false));
        assert!(app.remove_confirmed_thread("b", true));
        assert!(app.threads.is_empty() && app.input_message.is_empty());
    });
}

#[test]
fn stale_confirmation_never_falls_back_to_an_index_or_different_kind() {
    isolated(|app, _| {
        populate_threads(app);
        assert!(!app.remove_confirmed_thread("gone", false));
        assert!(!app.remove_confirmed_thread("b", false));
        assert_eq!(app.threads.len(), 3);
        assert_eq!(app.input_message, "first");
        assert_eq!(app.pending_attachments.len(), 1);
    });
}

#[test]
fn removing_selection_does_not_load_a_locked_neighbors_draft() {
    isolated(|app, _| {
        populate_threads(app);
        app.settings.hidden_chat_pin_enabled = true;
        app.settings.hidden_chat_pin_salt = "fixture".into();
        app.settings.hidden_chat_pin_hash = "fixture".into();
        app.threads[1].presentation.hidden = true;
        assert!(app.remove_confirmed_thread("a", false));
        assert!(app.input_message.is_empty());
        assert_eq!(app.draft_map.get("b").map(String::as_str), Some("second"));
        assert!(app.replying_to.is_none() && app.pending_attachments.is_empty());
    });
}

fn translation_target(text: &str) -> Thread {
    Thread {
        id: "a".into(),
        messages: vec![ChatMessage {
            id: "msg-a".into(),
            text: text.into(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn previous_translation(app: &mut ZaloGuiApp) -> GuiEvent {
    let message = app.threads[0].messages[0].clone();
    let ticket = app.begin_translation("a", false, &message).unwrap();
    GuiEvent::MessageTranslated {
        ticket,
        outcome: translation::Outcome::Translated("PRIVATE_TRANSLATION".into()),
    }
}

#[test]
fn translation_callback_cannot_cross_accounts_with_identical_ids_and_body() {
    isolated(|app, ctx| {
        app.threads = vec![translation_target("source")];
        let late = previous_translation(app);
        dispatch(app, ctx, login("account-b"));
        app.threads = vec![translation_target("source")];
        let current = previous_translation(app);
        dispatch(app, ctx, late);
        assert!(app.threads[0].messages[0].translation.is_none());
        assert_eq!(app.translations.len(), 1);
        dispatch(app, ctx, current);
        assert_eq!(
            app.threads[0].messages[0].translation.as_deref(),
            Some("PRIVATE_TRANSLATION")
        );
        assert!(app.translations.is_empty());
    });
}

#[test]
fn translation_callback_cannot_restore_recalled_content() {
    isolated(|app, ctx| {
        app.threads = vec![translation_target("source")];
        let late = previous_translation(app);
        app.threads[0].messages[0].text = "[Tin nhắn đã thu hồi]".into();
        dispatch(app, ctx, late);
        assert!(app.threads[0].messages[0].translation.is_none());
    });
}

#[test]
fn translation_callback_only_targets_the_selected_message_not_an_alias() {
    isolated(|app, ctx| {
        app.threads = vec![translation_target("source")];
        let late = previous_translation(app);
        app.threads[0].messages.insert(
            0,
            ChatMessage {
                id: "other".into(),
                client_message_id: "msg-a".into(),
                text: "source".into(),
                ..Default::default()
            },
        );
        dispatch(app, ctx, late);
        assert!(app.threads[0].messages[0].translation.is_none());
        assert_eq!(
            app.threads[0].messages[1].translation.as_deref(),
            Some("PRIVATE_TRANSLATION")
        );
    });
}

#[test]
fn translation_callback_rejects_edited_deleted_expired_ambiguous_or_locked_rows() {
    isolated(|app, ctx| {
        for condition in 0..8 {
            app.threads = vec![translation_target("source")];
            let late = previous_translation(app);
            let thread = &mut app.threads[0];
            match condition {
                0 => thread.messages[0].text = "edited".into(),
                1 => thread.messages[0].text = "[Tin nhắn đã bị xóa]".into(),
                2 => {
                    crate::chat::apply_vanish_expiry(&mut thread.messages[0]);
                }
                3 => thread.messages.push(thread.messages[0].clone()),
                4 => thread.is_group = true,
                5 => app.app_locked = true,
                6 => {
                    thread.messages[0].ts = 1_700_000_000_000;
                    thread.vanish = Some(crate::chat::VanishSetting {
                        duration_sec: 1,
                        started_at_sec: 1_700_000_000,
                    });
                }
                _ => thread.messages[0].backup_local_id = Some("replaced".into()),
            }
            dispatch(app, ctx, late);
            assert!(app.translations.is_empty());
            assert!(
                app.threads[0]
                    .messages
                    .iter()
                    .all(|m| m.translation.is_none()),
                "case {condition}"
            );
            app.app_locked = false;
        }
    });
}

#[test]
fn translation_callback_retry_retires_only_the_matching_request() {
    isolated(|app, ctx| {
        app.threads = vec![translation_target("source")];
        let message = app.threads[0].messages[0].clone();
        let ticket = app.begin_translation("a", false, &message).unwrap();
        assert!(app.begin_translation("a", false, &message).is_none());
        dispatch(
            app,
            ctx,
            GuiEvent::MessageTranslated {
                ticket: ticket.clone(),
                outcome: translation::Outcome::Failed,
            },
        );
        assert!(app.translations.is_empty());
        let retry = app.begin_translation("a", false, &message).unwrap();
        dispatch(
            app,
            ctx,
            GuiEvent::MessageTranslated {
                ticket,
                outcome: translation::Outcome::Translated("STALE".into()),
            },
        );
        assert_eq!(app.translations.len(), 1);
        assert!(app.threads[0].messages[0].translation.is_none());

        // Exercise the real worker decision without a request to any service.
        let mut session = Session::new(false, false, false).unwrap();
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        assert!(matches!(
            rt.block_on(retry.run(&session, "vi", "vi")),
            translation::Outcome::Stale
        ));
        session.login = Some(crate::session::LoginInfo {
            uin: app.user_uin.clone(),
            ..Default::default()
        });
        let outcome = rt.block_on(retry.run(&session, "vi", "vi"));
        assert!(matches!(outcome, translation::Outcome::Skipped));
        dispatch(
            app,
            ctx,
            GuiEvent::MessageTranslated {
                ticket: retry,
                outcome,
            },
        );
        assert!(app.translations.is_empty());
        app.request_translation("a", false, &message, "vi");
        assert!(
            app.translations.is_empty(),
            "closed worker retained the ticket"
        );
    });
}

#[test]
fn local_history_callback_refuses_stored_group_page_for_live_direct_conversation() {
    use crate::store::{MessageStore, StoredMessage};
    isolated(|app, ctx| {
        let mut db = MessageStore::open(":memory:").unwrap();
        let group = Thread {
            id: "shared".into(),
            is_group: true,
            ..Default::default()
        };
        let mut row = StoredMessage::from(&ChatMessage {
            id: "private-msg".into(),
            text: "PRIVATE_GROUP_CONTENT".into(),
            ts: 100,
            ..Default::default()
        });
        row.thread_id = group.id.clone();
        db.persist_mobile_batch(&group, [&row], None).unwrap();
        // The worker loads into a fresh thread, NOT the live thread that already has a kind.
        let mut page = Thread {
            id: group.id.clone(),
            ..Default::default()
        };
        db.hydrate_search_page(&mut page, MessageStore::PRELOAD_MSGS, Some("private-msg"))
            .unwrap();
        assert!(page.is_group && page.messages.len() == 1);
        let mut direct = Thread {
            id: group.id.clone(),
            ..Default::default()
        };
        direct.presentation.last_message_ts = 500;
        app.threads = vec![direct];
        let mut request = LocalHistoryRequest::new(
            &app.user_uin,
            &group.id,
            crate::account_manager::account_epoch(),
            1,
        );
        request.message = Some("private-msg".into());
        app.local_history_request = Some(request.clone());
        dispatch(
            app,
            ctx,
            GuiEvent::LocalHistoryLoaded {
                request: request.clone(),
                thread: Some(page.clone()),
            },
        );
        assert!(
            app.threads[0].messages.is_empty(),
            "group rows reached direct conversation"
        );
        assert!(!app.threads[0].is_group);
        assert!(app.quote_jump.is_none());
        assert!(app.local_history_failed);
        // A later selection must not legitimize the old request.
        app.threads[0].is_group = true;
        app.local_history_failed = false;
        dispatch(
            app,
            ctx,
            GuiEvent::LocalHistoryLoaded {
                request: request.clone(),
                thread: Some(page.clone()),
            },
        );
        assert!(app.threads[0].messages.is_empty() && !app.local_history_failed);
        // The same page for a fresh, correctly typed request may resolve the exact hit.
        request.group = true;
        request.sequence += 1;
        app.local_history_request = Some(request.clone());
        dispatch(
            app,
            ctx,
            GuiEvent::LocalHistoryLoaded {
                request,
                thread: Some(page),
            },
        );
        assert_eq!(app.threads[0].messages.len(), 1);
        assert!(app.quote_jump.is_some());
    });
}

#[test]
fn reaction_banner_hides_pin_chat_without_masking_other_conversations() {
    isolated(|app, ctx| {
        populate_threads(app);
        app.settings.enable_notifications = true;
        app.settings.play_notification_sound = false;
        app.settings.tray_bubble_mode = TrayBubbleMode::Full;
        app.settings.hidden_chat_pin_enabled = true;
        app.settings.hidden_chat_pin_salt = "fixture".into();
        app.settings.hidden_chat_pin_hash = "fixture".into();
        app.threads[1].presentation.hidden = true;
        for thread in &mut app.threads {
            thread.name = format!("name-{}", thread.id);
            thread.avatar = Some(format!("avatar-{}", thread.id));
            thread.messages[0].is_outgoing = true;
            thread.messages[0].text = format!("text-{}", thread.id);
        }
        // A reaction timestamp is not the target identity; a different thread may share it.
        app.threads[0].messages[0].ts = 123;
        app.threads[1].messages[0].ts = 456;
        assert!(!app.should_mask_notifications());
        let event = |app: &mut ZaloGuiApp, tid: &str, eid: &str| {
            let reaction = crate::reactions::ReactionEvent {
                message_id: format!("msg-{tid}"),
                thread_id: tid.into(),
                sender_id: "other".into(),
                event_id: eid.into(),
                ts: 123,
                r_type: 1,
                emoji: "♥".into(),
                ..Default::default()
            };
            dispatch(app, ctx, GuiEvent::ReactionEventsReceived(vec![reaction]));
            app.incoming_popup.take().unwrap()
        };
        let visible = event(app, "a", "1");
        assert_eq!(visible.sender_name, "name-a");
        assert!(visible.preview_text.contains("text-a"));
        assert_eq!(visible.avatar_url.as_deref(), Some("avatar-a"));
        let hidden = event(app, "b", "2");
        assert_eq!(hidden.thread_id, "b");
        assert!(hidden.is_group);
        let masked = crate::app_lock::mask_notification_content(true, true, "", "", 1);
        assert_eq!(
            (hidden.sender_name.clone(), hidden.preview_text.clone()),
            masked
        );
        assert!(hidden.avatar_url.is_none());
        let banners = [visible, hidden].map(|p| {
            (
                p.thread_id,
                p.sender_name,
                p.avatar_url,
                p.is_group,
                p.preview_text,
            )
        });
        let native = reaction_os_notify_payloads(false, &banners);
        assert_eq!(native.len(), 2);
        assert_eq!(native[0].0, "name-a");
        assert_eq!(native[1], masked);

        app.unlocked_hidden_threads.insert("b".into());
        let unlocked = event(app, "b", "3");
        assert_eq!(unlocked.sender_name, "name-b");
        assert!(unlocked.preview_text.contains("text-b"));
        assert_eq!(unlocked.avatar_url.as_deref(), Some("avatar-b"));

        app.settings.hidden_threads.insert("a".into());
        let local = event(app, "a", "4");
        assert_eq!((local.sender_name, local.preview_text), masked);
        assert!(local.avatar_url.is_none());
        app.app_locked = true;
        app.app_lock_config.hide_notifications_when_locked = true;
        let locked = event(app, "b", "5");
        assert_eq!((locked.sender_name, locked.preview_text), masked);
        assert!(locked.avatar_url.is_none());

        // No loaded target means no banner, even if the event carries a thread id.
        let missing = crate::reactions::ReactionEvent {
            message_id: "missing".into(),
            thread_id: "b".into(),
            sender_id: "other".into(),
            event_id: "6".into(),
            ts: 123,
            r_type: 1,
            ..Default::default()
        };
        dispatch(app, ctx, GuiEvent::ReactionEventsReceived(vec![missing]));
        assert!(app.incoming_popup.is_none());
        assert!(app.reaction_banner_mark.1.pending.contains(&6));
        assert_eq!(app.reaction_unread_counts.get("b"), Some(&3));
    });
}

#[test]
fn reaction_target_requires_unique_owner_and_message_identity() {
    let conversation = |group: bool| Thread {
        id: "42".into(),
        is_group: group,
        messages: vec![ChatMessage {
            id: "s1".into(),
            client_message_id: "c1".into(),
            ts: 123,
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut threads = [conversation(false), conversation(true)];
    let mut ev = crate::reactions::ReactionEvent {
        thread_id: "g42".into(),
        message_id: "s1".into(),
        ts: 123,
        ..Default::default()
    };
    assert!(find_reaction_target(&threads, &ev).unwrap().0.is_group);
    ev.thread_id = "u42".into();
    assert!(!find_reaction_target(&threads, &ev).unwrap().0.is_group);
    for ambiguous in ["42", "", "missing"] {
        ev.thread_id = ambiguous.into();
        assert!(find_reaction_target(&threads, &ev).is_none());
    }
    ev.thread_id = "g42".into();
    ev.client_message_id = "c1".into();
    ev.message_id = "other".into();
    assert!(find_reaction_target(&threads, &ev).is_none());
    ev.message_id.clear();
    assert!(find_reaction_target(&threads, &ev).unwrap().0.is_group);
    threads[1]
        .messages
        .push(conversation(true).messages.remove(0));
    assert!(find_reaction_target(&threads, &ev).is_none());
    ev.client_message_id.clear();
    assert!(find_reaction_target(&threads, &ev).is_none());
}

#[test]
fn reaction_event_counts_once_and_keeps_intentional_skips_resolved() {
    isolated(|app, ctx| {
        populate_threads(app);
        app.settings.enable_notifications = true;
        app.settings.play_notification_sound = false;
        app.settings.tray_bubble_mode = TrayBubbleMode::Full;
        app.threads[1].messages[0].is_outgoing = true;
        let mut event = crate::reactions::ReactionEvent {
            thread_id: "b".into(),
            message_id: "msg-b".into(),
            sender_id: "other".into(),
            event_id: "11".into(),
            r_type: 1,
            ..Default::default()
        };
        let push = |app: &mut ZaloGuiApp, ev: &crate::reactions::ReactionEvent| {
            dispatch(app, ctx, GuiEvent::ReactionEventsReceived(vec![ev.clone()]));
            assert!(app.reaction_banner_mark.1.is_done(ev));
            app.incoming_popup.take()
        };
        assert_eq!(push(app, &event).unwrap().thread_id, "b");
        assert!(push(app, &event).is_none());
        event.event_id = "12".into();
        event.r_type = -1;
        assert!(push(app, &event).is_none());
        event.event_id = "13".into();
        event.r_type = 1;
        event.sender_id = app.user_uin.clone();
        assert!(push(app, &event).is_none());
        event.event_id = "14".into();
        event.sender_id = "other".into();
        app.threads[1].presentation.muted = true;
        assert!(push(app, &event).is_none());
        app.threads[1].presentation.muted = false;
        app.selected_thread_index = 1;
        ctx.input_mut(|input| input.focused = true);
        event.event_id = "15".into();
        assert_eq!(push(app, &event).unwrap().thread_id, "b");
        assert_eq!(app.reaction_unread_counts.get("b"), Some(&1));
    });
}
