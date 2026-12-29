; 有声书下载器 EXE 安装程序（Inno Setup 6 / 7）
; 编译：ISCC.exe /DMyAppVersion=0.1.3 installer.iss
; 产物：Release\AudioBook Downloader_v0.1.3-Lite-Setup.exe / Full-FFmpeg_<ver>-Setup.exe

#define MyAppName "有声书下载器"
#define MyAppSlug "AudioBook Downloader"
#ifndef MyAppVersion
#define MyAppVersion "0.1.3"
#endif
#ifndef MyOutputBaseName
#define MyOutputBaseName "AudioBook Downloader_v" + MyAppVersion + "-Lite-Setup"
#endif
#define MyAppInstallDir "AudioBook Downloader"
#define MyAppPublisher "AudioBook Downloader"
#define MyAppExeName "有声书下载器.exe"
#define MyAppIcon "installer_icon.ico"
#define StagingDir "..\staging"

[Setup]
AppId={{8F1C9E5A-2D4B-4A6F-BB33-7E3D5A1C9B42}
AppName={cm:AppDisplayName}
AppVersion={#MyAppVersion}
AppVerName={cm:AppDisplayName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
VersionInfoVersion={#MyAppVersion}.0
VersionInfoProductVersion={#MyAppVersion}.0
VersionInfoProductName={#MyAppSlug}
VersionInfoDescription={#MyAppSlug} Setup
DefaultDirName={autopf}\{#MyAppInstallDir}
DefaultGroupName={cm:AppDisplayName}
DisableProgramGroupPage=yes
OutputDir=..\..\Release
OutputBaseFilename={#MyOutputBaseName}
Compression=lzma2/max
SolidCompression=yes
#define LightSurface "FFFFFF"
#define DarkSurface "202020"
WizardStyle=modern dynamic hidebevels
WizardBackColor=${#LightSurface}
WizardBackColorDynamicDark=${#DarkSurface}
WizardImageBackColor=${#LightSurface}
WizardImageBackColorDynamicDark=${#DarkSurface}
WizardSmallImageBackColor=${#LightSurface}
WizardSmallImageBackColorDynamicDark=${#DarkSurface}
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile={#MyAppIcon}
UninstallDisplayIcon={app}\{#MyAppExeName}
DiskSpanning=no
LanguageDetectionMethod=uilanguage
ShowLanguageDialog=auto

[Languages]
Name: "chinesesimplified"; MessagesFile: "compiler:Languages\ChineseSimplified.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
chinesesimplified.AppDisplayName=有声书下载器
english.AppDisplayName=AudioBook Downloader
chinesesimplified.CreateDesktopIcon=创建桌面快捷方式
english.CreateDesktopIcon=Create a desktop shortcut
chinesesimplified.AdditionalIcons=附加任务:
english.AdditionalIcons=Additional tasks:
chinesesimplified.LaunchApp=启动 有声书下载器
english.LaunchApp=Launch AudioBook Downloader

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "{#StagingDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{cm:AppDisplayName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{cm:AppDisplayName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchApp}"; Flags: nowait postinstall skipifsilent runasoriginaluser

[UninstallDelete]
Type: filesandordirs; Name: "{app}\data"
Type: filesandordirs; Name: "{app}\logs"

[Code]
function DwmSetWindowAttribute(Wnd: HWND; Attr: Cardinal; var Value: Cardinal; Size: Cardinal): Integer;
  external 'DwmSetWindowAttribute@dwmapi.dll stdcall delayload';

#include "wizard-scroll.iss"

procedure InitializeWizard;
var
  Surface: Cardinal;
begin
  SizeWizard;
  WizardForm.ReadyMemo.BorderStyle := bsNone;
  WizardForm.ReadyMemo.TabStop := True;
  WizardForm.ReadyMemo.ScrollBars := ssVertical;
  WizardForm.ReadyMemo.WordWrap := True;
  if IsDarkInstallMode then
    Surface := ${#DarkSurface}
  else
    Surface := ${#LightSurface};
  { Preserve the native caption and buttons. Older systems keep their default. }
  try
    if DwmSetWindowAttribute(WizardForm.Handle, 35, Surface, 4) <> 0 then
      Log('Using system caption color');
  except
    Log(GetExceptionMessage);
  end;
end;
