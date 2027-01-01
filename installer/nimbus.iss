; Nimbus installer - a deliberately small, modern Inno Setup wizard.
; Build it from the repository root with:
;   ISCC.exe /DMyAppVersion=0.6.1 installer\nimbus.iss
; CI passes the Cargo.toml version automatically.

#ifndef MyAppVersion
  #define MyAppVersion "0.6.1"
#endif

#define MyAppName "Nimbus"
#define MyAppPublisher "Suushian"
#define MyAppExeName "nimbus.exe"

[Setup]
AppId={{E8B7F03C-5D6A-4C0E-9B2F-7A1C4D8E6F20}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL=https://github.com/Suushian/Test-App
AppSupportURL=https://github.com/Suushian/Test-App/issues
VersionInfoVersion={#MyAppVersion}
VersionInfoCompany={#MyAppPublisher}
VersionInfoDescription=Nimbus Installer
VersionInfoProductName={#MyAppName}
VersionInfoProductVersion={#MyAppVersion}
DefaultDirName={localappdata}\Programs\Nimbus
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyMemo=yes
DefaultGroupName=Nimbus
PrivilegesRequired=lowest
ArchitecturesAllowed=x64
ArchitecturesInstallIn64BitMode=x64
MinVersion=10.0
OutputDir=..\dist-installer
OutputBaseFilename=Nimbus-Setup-{#MyAppVersion}
Compression=lzma2/normal
SolidCompression=yes
WizardStyle=modern
SetupIconFile=..\assets\nimbus.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
CloseApplications=yes
RestartApplications=no
ShowLanguageDialog=no

[Messages]
WelcomeLabel1=Nimbus
WelcomeLabel2=Your day, beautifully organized.%n%nSetup will install Nimbus for your user account. No administrator rights are needed.
ReadyLabel1=Ready to install
ReadyLabel2a=Nimbus will be installed in your user profile. Your existing tasks and settings will not be changed.
ReadyLabel2b=Click Install to continue.
FinishedHeadingLabel=Nimbus is installed
FinishedLabel=Setup has finished installing Nimbus on your computer.%n%nYour tasks and settings are stored separately and will be kept if you uninstall Nimbus.
FinishedLabelNoIcons=Setup has finished installing Nimbus on your computer.%n%nYour tasks and settings are stored separately and will be kept if you uninstall Nimbus.

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional shortcut:"; Flags: unchecked

[Files]
Source: "..\target\release\nimbus.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Nimbus"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; Comment: "A minimal daily task tracker"
Name: "{autodesktop}\Nimbus"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; Comment: "A minimal daily task tracker"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Launch Nimbus"; Flags: nowait postinstall skipifsilent
