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
