type
  TAttributeTag = record
    Attributes, Tag: Cardinal;
  end;

function NativeOpen(Path: String; Access, Share: Cardinal; Security: Int64;
  Creation, Flags: Cardinal; Template: Int64): Int64;
external 'CreateFileW@kernel32.dll stdcall';
function NativeAttributes(Path: String): Cardinal;
external 'GetFileAttributesW@kernel32.dll stdcall';
function ReadAttributes(Handle: Int64; InfoClass: Cardinal; var Info: TAttributeTag;
  Size: Cardinal): Boolean;
external 'GetFileInformationByHandleEx@kernel32.dll stdcall';
function MarkDeleted(Handle: Int64; InfoClass: Cardinal; var Disposition: Cardinal;
  Size: Cardinal): Boolean;
external 'SetFileInformationByHandle@kernel32.dll stdcall';
function NativeClose(Handle: Int64): Boolean;
external 'CloseHandle@kernel32.dll stdcall';

function Missing(Path: String): Boolean;
var
  ErrorCode: Integer;
begin
  Result := NativeAttributes(Path) = $FFFFFFFF;
  ErrorCode := DLLGetLastError;
  Result := Result and ((ErrorCode = 2) or (ErrorCode = 3));
end;

function PlainPath(Path: String): Boolean;
var
  Attr: Cardinal;
begin
  Result := False;
  Path := RemoveBackslashUnlessRoot(Path);
  if (Length(Path) < 4) or (Copy(Path, 2, 2) <> ':\') then exit;
  while Length(Path) > 3 do begin
    Attr := NativeAttributes(Path);
    if Attr = $FFFFFFFF then begin
      if not Missing(Path) then exit;
    end else if (Attr and $400) <> 0 then exit;
    Path := RemoveBackslashUnlessRoot(ExtractFileDir(Path));
  end;
  Result := True;
end;

// Open each component without traversing a reparse point. Keep ancestors open
// without FILE_SHARE_DELETE until the child is closed. Never delete by path.
function Visit(Path, Tail: String; Depth: Integer; Erase: Boolean): Boolean;
var
  Access, Share, Disposition: Cardinal;
  Handle: Int64;
  Info: TAttributeTag;
  Item: TFindRec;
  Child: String;
  Split: Integer;
begin
  Result := False;
  if (Depth > 64) or (Length(Path) >= 260) then exit;
  Access := $80; // FILE_READ_ATTRIBUTES
  Share := 1;
  if Tail = '' then begin
    Access := Access or $10000; // DELETE also probes for locks during preflight
  end;
  Handle := NativeOpen(Path, Access, Share, 0, 3, $02200000, 0);
  if Handle = -1 then exit;
  try
    if not ReadAttributes(Handle, 9, Info, 8) then exit;
    if (Info.Attributes and $400) <> 0 then exit;
    if Tail <> '' then begin
      if (Info.Attributes and 16) = 0 then exit;
      Split := Pos('\', Tail + '\');
      Child := AddBackslash(Path) + Copy(Tail, 1, Split - 1);
      Result := Visit(Child, Copy(Tail, Split + 1, Length(Tail)), Depth + 1, Erase);
      exit;
    end;
    if (Info.Attributes and 16) <> 0 then begin
      // FindFirst does not share DELETE. Pin the directory during enumeration
      // with a read handle, then reopen the empty leaf without following links.
      NativeClose(Handle);
      Handle := NativeOpen(Path, $80, 1, 0, 3, $02200000, 0);
      if Handle = -1 then exit;
      if not ReadAttributes(Handle, 9, Info, 8) then exit;
      if (Info.Attributes and $410) <> 16 then exit;
      if not FindFirst(AddBackslash(Path) + '*', Item) then exit;
      try
        repeat
          if (Item.Name <> '.') and (Item.Name <> '..') then begin
            if (Item.Attributes and $400 <> 0) or
               (Pos(Copy(Item.Name, Length(Item.Name), 1), '. ') <> 0) or
               (Pos(':', Item.Name) <> 0) or
               (CompareText(Item.Name, 'START_NHEVIO.cmd') = 0) then exit;
            Child := AddBackslash(Path) + Item.Name;
            if not Visit(Child, '', Depth + 1, Erase) then exit;
          end;
        until not FindNext(Item);
      finally
        FindClose(Item);
      end;
      if Erase then begin
        NativeClose(Handle);
        Handle := NativeOpen(Path, Access, Share, 0, 3, $02200000, 0);
        if Handle = -1 then exit;
        if not ReadAttributes(Handle, 9, Info, 8) then exit;
        if (Info.Attributes and $410) <> 16 then exit;
      end;
    end else if (Info.Attributes and 1) <> 0 then exit;
    if Erase then begin
      Disposition := 1;
      if not MarkDeleted(Handle, 4, Disposition, 4) then exit;
    end;
    Result := True;
  finally
    if Handle <> -1 then NativeClose(Handle);
  end;
end;

function RemoveProfile: Boolean;
var
  Profile, Base, Tail: String;
begin
  Result := False;
  Profile := ExpandConstant('{#Data}');
  if not PlainPath(Profile) then exit;
  if Missing(Profile) then begin
    Result := True;
    exit;
  end;
  if not DirExists(Profile) then exit;
  Base := Copy(Profile, 1, 3);
  Tail := Copy(Profile, 4, Length(Profile));
  if not Visit(Base, Tail, 0, False) then exit;
  if not Visit(Base, Tail, 0, True) then exit;
  Result := Missing(Profile);
end;
