; Aimio-MD 安装包（Inno Setup 6；参考 cpui 分发文档与原 Aimio installer/aimio.iss）。
; 构建：先 cargo build --release -p aimio，再 ISCC.exe installer\aimio-md.iss
; 产物：dist\aimio-md-{版本}-setup.exe（版本号从 exe 版本资源读取）。

#define ExePath "..\target\release\aimio-md.exe"
#define VerA
#define VerB
#define VerC
#define VerD
#define VerOK GetVersionComponents(ExePath, VerA, VerB, VerC, VerD)
#if VerOK == ""
  #error "未能读取 aimio-md.exe 的版本资源：请先执行 cargo build --release -p aimio"
#endif
#define MyAppVersion Str(VerA) + "." + Str(VerB) + "." + Str(VerC)
#define MyAppName "Aimio-MD"
#define MyAppPublisher "Aimio"
#define MyAppExeName "aimio-md.exe"

[Setup]
AppId={{3B9A2E61-5F4C-4B0E-8D6F-0A7C1D2E9B44}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
OutputDir=..\dist
OutputBaseFilename=aimio-md-{#MyAppVersion}-setup
SetupIconFile=..\crates\aimio-app\assets\brand\aimio-md.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=admin
; 关联变更后通知资源管理器刷新（右键「打开方式」/默认应用）。
ChangesAssociations=yes
; 应用内更新（原 Aimio 口径）：覆盖升级前自动关闭仍在运行的 Aimio-MD。
CloseApplications=yes
RestartApplications=yes

[Languages]
Name: "chinesesimplified"; MessagesFile: "ChineseSimplified.isl"

[Tasks]
Name: "desktopicon"; Description: "创建桌面快捷方式"; GroupDescription: "附加任务:"; Flags: unchecked

[Registry]
; .md 文件关联：安装后在右键「打开方式」与「属性 → 打开方式 → 更改」里可选 Aimio-MD，
; 也可在「设置 → 默认应用」按文件类型指定它；不静默抢占系统默认（Windows 10/11 限制）。
Root: HKA; Subkey: "Software\Classes\Aimio-MD.md"; ValueType: string; ValueName: ""; ValueData: "Aimio-MD Markdown 文档"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Aimio-MD.md\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\{#MyAppExeName},0"
Root: HKA; Subkey: "Software\Classes\Aimio-MD.md\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""
Root: HKA; Subkey: "Software\Classes\.md\OpenWithProgids"; ValueType: string; ValueName: "Aimio-MD.md"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "{#MyAppName}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".md"; ValueData: ""; Flags: uninsdeletevalue
; 默认应用「按应用」条目与文件类型能力。
Root: HKA; Subkey: "Software\{#MyAppName}\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "{#MyAppName}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\{#MyAppName}\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "Aimio-MD Markdown 阅读与翻译编辑器"
Root: HKA; Subkey: "Software\{#MyAppName}\Capabilities\FileAssociations"; ValueType: string; ValueName: ".md"; ValueData: "Aimio-MD.md"
Root: HKA; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "{#MyAppName}"; ValueData: "Software\{#MyAppName}\Capabilities"; Flags: uninsdeletevalue

[Files]
Source: "..\target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\THIRD-PARTY-NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "启动 {#MyAppName}"; Flags: nowait postinstall skipifsilent
; 静默覆盖升级时以原登录用户普通权限重新拉起新版。
Filename: "{app}\{#MyAppExeName}"; Flags: nowait runasoriginaluser skipifnotsilent
