; MiruSync T053. Build only from the verified portable package, never a target tree.
; Pass SourceDir, OutputDir and a numeric AppVersion to ISCC (see README.md).
#if Ver < 0x07010100
  #error Use Inno Setup 7.1.1 or newer.
#endif
#ifndef SourceDir
  #error SourceDir must point to the verified staging directory.
#endif
#ifndef OutputDir
  #error OutputDir must point to the installer output directory.
#endif
#ifndef AppVersion
  #error AppVersion must be a numeric version, e.g. 0.1.0.
#endif

[Setup]
; This GUID, per-user scope and 64-bit install mode identify upgrades. Do not rotate.
AppId={{1FC9E468-C99C-4C11-BD53-E4B1573FD282}
AppName=MiruSync
AppVersion={#AppVersion}
AppPublisher=Herbertofury
AppPublisherURL=https://github.com/Herbertofury/MiruSync
AppSupportURL=https://github.com/Herbertofury/MiruSync/issues
VersionInfoVersion={#AppVersion}
VersionInfoProductName=MiruSync
VersionInfoDescription=MiruSync x64 Setup
SetupArchitecture=x64
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
; GSMTC API floor, not a claim that all Windows 10 builds have been tested.
MinVersion=10.0.17763
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\MiruSync
UsePreviousAppDir=yes
DisableDirPage=auto
DisableProgramGroupPage=yes
DisableReadyPage=no
WizardStyle=modern dynamic
CloseApplications=no
RestartApplications=no
Uninstallable=yes
CreateUninstallRegKey=yes
UninstallLogMode=append
UninstallDisplayName=MiruSync
UninstallDisplayIcon={app}\mirusync.exe
SourceDir={#SourceDir}
OutputDir={#OutputDir}
OutputBaseFilename=MiruSync-{#AppVersion}-Windows-x64-Setup
Compression=lzma2
SolidCompression=yes

[Files]
; Explicit and mandatory. Never include a profile, DB, token, arbitrary file or folder.
Source: "mirusync.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "miru-tool.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "miru-bridge.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "STATUS.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "LICENSE-GPUI"; DestDir: "{app}"; Flags: ignoreversion
Source: "watchlist-review.json"; DestDir: "{app}"; Flags: ignoreversion
Source: "BUILD.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "SHA256SUMS"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\MiruSync"; Filename: "{app}\mirusync.exe"; WorkingDir: "{app}"; Comment: "Open your local media library"

[Code]
const
  WebViewClient = 'Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';

function HasWebView2(RootKey: HKEY): Boolean;
var
  VersionText: String;
  InstalledVersion: Int64;
begin
  Result := RegQueryStringValue(RootKey, WebViewClient, 'pv', VersionText) and
            StrToVersion(VersionText, InstalledVersion) and
            (InstalledVersion > 0);
end;

function UpdateReadyMemo(Space, NewLine, MemoUserInfoInfo, MemoDirInfo,
  MemoTypeInfo, MemoComponentsInfo, MemoGroupInfo, MemoTasksInfo: String): String;
begin
  Result := 'Install for this Windows user only:' + NewLine +
    Space + WizardDirValue + NewLine + NewLine +
    'Close MiruSync and its command-line tools first. Open MiruSync from Start after installation.' +
    NewLine + NewLine +
    'Your library and website profile are separate from the program. Uninstalling keeps both.';
  if not (HasWebView2(HKLM32) or HasWebView2(HKCU)) then
    Result := Result + NewLine + NewLine +
      'Microsoft Edge WebView2 Runtime was not detected. Use the system browser or install ' +
      'the optional Evergreen Runtime for MiruBrowse:' + NewLine +
      'https://developer.microsoft.com/microsoft-edge/webview2/';
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  { This x64 setup checks native System32, not SysWOW64. No downloads or elevation. }
  if not FileExists(ExpandConstant('{sys}\VCRUNTIME140.dll')) or
     not FileExists(ExpandConstant('{sys}\VCRUNTIME140_1.dll')) then
    Result := 'Install or repair the Microsoft Visual C++ v14 Redistributable (x64), ' +
      'then run MiruSync Setup again.' + #13#10 + 'https://aka.ms/vc14/vc_redist.x64.exe';
end;
