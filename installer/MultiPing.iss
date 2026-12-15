; MultiPing Windows 설치/제거 스크립트 (Inno Setup 6)
; GitHub Actions Windows 러너에서 ISCC.exe로 컴파일한다.
;   ISCC.exe /DMyAppVersion=1.2.3 /DSourceExe=C:\path\MultiPing.exe /DSourceLicense=C:\path\Pretendard-LICENSE.txt /DOutputDir=C:\path\dist installer\MultiPing.iss
; /D로 넘기지 않고 직접 컴파일할 때를 위한 기본값(스크립트 위치 기준 상대 경로).
#ifndef MyAppVersion
  #define MyAppVersion "0.0.0"
#endif
#ifndef SourceExe
  #define SourceExe "..\dist\MultiPing.exe"
#endif
#ifndef SourceLicense
  #define SourceLicense "..\assets\fonts\Pretendard-LICENSE.txt"
#endif
#ifndef OutputDir
  #define OutputDir "..\dist"
#endif

#define MyAppName "MultiPing"
#define MyAppExeName "MultiPing.exe"
#define MyAppLicenseName "Pretendard-LICENSE.txt"

[Setup]
AppId={{6E1B7D33-8C4A-4F55-9C0E-2D3A5F71B4C8}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
OutputDir={#OutputDir}
OutputBaseFilename=MultiPingSetup-v{#MyAppVersion}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
; 관리자 권한 없이 현재 사용자 전용으로 설치한다(PrivilegesRequired=lowest).
; 이때 {autopf} 는 사용자별 Programs 폴더(%LOCALAPPDATA%\Programs)로 확장된다.
PrivilegesRequired=lowest
; x64 Windows만 허용하고 64비트 설치 모드로 설치한다.
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
; 설치 화면 언어: Windows 표시 언어가 한국어면 한국어, 그 외는 영어. 언어 선택 창은 띄우지 않는다.
ShowLanguageDialog=no
LanguageDetectionMethod=uilanguage
; 설치 중 실행 중인 MultiPing을 닫고(재시작 관리자), 설치 뒤 자동 재기동하지 않는다.
CloseApplications=yes
RestartApplications=no
; 제거 항목(프로그램 추가/제거) 이름과 아이콘.
UninstallDisplayName={#MyAppName}
UninstallDisplayIcon={app}\{#MyAppExeName}
; 설치 프로그램(MultiPingSetup) 자체 아이콘. 경로는 이 스크립트 위치 기준 상대 경로다.
SetupIconFile=..\assets\icon\multiping.ico

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "korean"; MessagesFile: "compiler:Languages\Korean.isl"

[CustomMessages]
english.CloseFailedInstall=Could not close the running MultiPing. Close the app and run setup again.
korean.CloseFailedInstall=실행 중인 MultiPing을 종료하지 못했습니다. 앱을 닫은 뒤 다시 실행해 주세요.
english.CloseFailedUninstall=Could not close the running MultiPing. Close the app and uninstall again.
korean.CloseFailedUninstall=실행 중인 MultiPing을 종료하지 못했습니다. 앱을 닫은 뒤 다시 제거해 주세요.

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "{#MyAppExeName}"; Flags: ignoreversion
Source: "{#SourceLicense}"; DestDir: "{app}"; DestName: "{#MyAppLicenseName}"; Flags: ignoreversion
; pinginfo_hosts.txt, pinginfo_settings.txt, pinginfo_export_*.csv 는 앱이 {app} 에 직접 쓰는
; 사용자 데이터다. 여기 설치 항목으로 등록하지 않으므로 제거 시 삭제되지 않고 그대로 남는다.
; 제거 때 {app} 전체를 지우면 사용자 데이터까지 사라지므로 [UninstallDelete] 는 쓰지 않는다.

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; IconFilename: "{app}\{#MyAppExeName}"; Comment: "{#MyAppName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; IconFilename: "{app}\{#MyAppExeName}"; Comment: "{#MyAppName}"; Tasks: create_desktop_icon

[Tasks]
Name: "create_desktop_icon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Run]
; 대화형 설치에서만 선택할 수 있다(postinstall = 완료 화면 체크박스, skipifsilent = 무음 설치 제외).
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#MyAppName}}"; WorkingDir: "{app}"; Flags: nowait postinstall skipifsilent

[Code]
{ 실행 중인 MultiPing을 강제로 종료한다. 128은 종료할 프로세스가 없다는 뜻이다. }
function CloseMultiPing: Boolean;
var
  ResultCode: Integer;
begin
  Result := Exec(ExpandConstant('{sys}\taskkill.exe'),
                 '/F /IM MultiPing.exe',
                 '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Result := Result and ((ResultCode = 0) or (ResultCode = 128));
end;

{ 설치 파일이 잠기지 않도록 실행 중인 MultiPing을 먼저 종료한다. }
function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if not CloseMultiPing then
    Result := CustomMessage('CloseFailedInstall');
end;

{ 제거 중에도 실행 파일이 잠기지 않도록 MultiPing을 먼저 종료한다. }
function InitializeUninstall: Boolean;
begin
  Result := CloseMultiPing;
  if not Result then
    MsgBox(CustomMessage('CloseFailedUninstall'), mbError, MB_OK);
end;

