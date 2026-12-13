#define Data "{tmp}\Synthetic\Data"
[Setup]
AppName=Nhevio Fixture
AppVersion=1
PrivilegesRequired=lowest
SetupArchitecture=x64
CreateAppDir=no
Uninstallable=no
OutputDir=..\dist\installer-tests
OutputBaseFilename=fixture
[Code]
#include "..\packaging\windows\profile-cleanup.iss"
procedure Require(Value: Boolean; Name: String);
begin
  if not Value then RaiseException('FAIL ' + Name);
  Log('PASS ' + Name);
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Profile, Probe, Outside: String;
  Stream: TFileStream;
begin
  if CurStep <> ssInstall then exit;
  Profile := ExpandConstant('{#Data}');
  Probe := Profile + '\nested\db.sqlite-wal';
  Outside := Profile + '\..\outside.txt';
  Require(RemoveProfile, 'absent');
  Require(ForceDirectories(Profile + '\nested'), 'mkdir');
  Require(ForceDirectories(Profile + '\empty'), 'empty');
  Require(SaveStringToFile(Outside, 'fixture', False), 'outside');
  Require(SaveStringToFile(Profile + '\probe', 'fixture', False), 'canary');
  Require(SaveStringToFile(Probe, 'fixture', False), 'wal');
  Stream := TFileStream.Create(Probe, fmOpenReadWrite or fmShareExclusive);
  try
    Require(not RemoveProfile, 'locked');
    Require(FileExists(Profile + '\probe'), 'no partial');
  finally
    Stream.Free;
  end;
  Require(SaveStringToFile(Profile + '\START_NHEVIO.cmd', 'fixture', False), 'portable');
  Require(not RemoveProfile, 'portable protected');
  Require(DeleteFile(Profile + '\START_NHEVIO.cmd'), 'remove test marker');
  Require(RemoveProfile, 'remove');
  Require(not DirExists(Profile), 'absent after');
  Require(FileExists(Outside), 'outside preserved');
end;
