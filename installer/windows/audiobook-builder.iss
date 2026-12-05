; VOXPrint AI Audiobook Builder: Windows installer (Inno Setup 6). No administrator rights needed.
; Build:  ISCC.exe /DAppVersion=0.1.0 /DBinDir=<dir with the two .exe> /DUvExe=<path to uv.exe> installer\windows\audiobook-builder.iss
; The folder layout under {app} mirrors the Linux install prefix:
;   bin\  share\voxprint-audiobook\  share\worker\  scripts\  tools\uv.exe  mdl.json  docs
#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif
#ifndef BinDir
  #define BinDir "..\..\target\release"
#endif
#ifndef UvExe
  #define UvExe "..\..\target\installer-tools\uv.exe"
#endif
#define Root "..\.."
#define AppName "VOXPrint AI Audiobook Builder"

[Setup]
AppId={{D35CB652-07B7-4C6A-ACA3-B675C87B04BD}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=Aleksandr Mitroshenkov
AppPublisherURL=https://github.com/Mitroshenkov87/voxprint-audiobook-builder
AppSupportURL=https://github.com/Mitroshenkov87/voxprint-audiobook-builder/issues
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
ShowLanguageDialog=yes
LanguageDetectionMethod=uilanguage
LicenseFile={#Root}\target\installer-tools\EULA.txt
InfoBeforeFile={#Root}\target\installer-tools\THIRD_PARTY_NOTICES.txt
OutputDir={#Root}\target\installer
OutputBaseFilename=VOXPrint-Audiobook-Builder-Setup-{#AppVersion}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\bin\voxprint-audiobook-ui.exe
UninstallDisplayName={#AppName}

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"

[CustomMessages]
english.EngineGroup=Narration engine (Python worker with Qwen3-TTS; needs the internet)
english.EngineCuda=NVIDIA GPU (CUDA 13): fast narration, about 4 GB download
english.EngineCpu=CPU only: slow narration, about 1 GB download
english.EngineNone=None for now (mock engine only); add it later by running scripts\windows-post-install.ps1
english.ModelGroup=Models (downloaded through VOXPrint MDL into the shared model store)
english.ModelBase=Narrator model and four ready voices (about 4.7 GB)
english.ModelRu=Optional Russian narration model with stress data (about 5 GB; choose it if you narrate Russian books)
english.PathTask=Add the voxprint-audiobook command to the PATH of my user account
english.SettingUp=Setting up the narration engine and models (a console window shows progress)...
english.KeepNote=Your projects, voices and downloaded models are kept when you uninstall.
russian.EngineGroup=Движок озвучивания (Python-воркер с Qwen3-TTS; нужен интернет)
russian.EngineCuda=Видеокарта NVIDIA (CUDA 13): быстрое озвучивание, загрузка около 4 ГБ
russian.EngineCpu=Только процессор: медленное озвучивание, загрузка около 1 ГБ
russian.EngineNone=Пока без движка (только тестовый); добавить позже можно скриптом scripts\windows-post-install.ps1
russian.ModelGroup=Модели (скачиваются через VOXPrint MDL в общее хранилище моделей)
russian.ModelBase=Основная модель диктора и четыре готовых голоса (около 4,7 ГБ)
russian.ModelRu=Необязательная русская модель озвучивания с данными об ударениях (около 5 ГБ; нужна для русских книг)
russian.PathTask=Добавить команду voxprint-audiobook в PATH моей учётной записи
russian.SettingUp=Настройка движка озвучивания и моделей (прогресс виден в окне консоли)...
russian.KeepNote=Ваши проекты, голоса и скачанные модели при удалении сохраняются.

[Tasks]
Name: "engine_cuda"; Description: "{cm:EngineCuda}"; GroupDescription: "{cm:EngineGroup}"; Flags: exclusive
Name: "engine_cpu"; Description: "{cm:EngineCpu}"; GroupDescription: "{cm:EngineGroup}"; Flags: exclusive unchecked
Name: "engine_none"; Description: "{cm:EngineNone}"; GroupDescription: "{cm:EngineGroup}"; Flags: exclusive unchecked
Name: "model_base"; Description: "{cm:ModelBase}"; GroupDescription: "{cm:ModelGroup}"
Name: "model_ru"; Description: "{cm:ModelRu}"; GroupDescription: "{cm:ModelGroup}"; Flags: unchecked
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "addpath"; Description: "{cm:PathTask}"; Flags: unchecked

[Files]
Source: "{#BinDir}\voxprint-audiobook.exe"; DestDir: "{app}\bin"; Flags: ignoreversion
Source: "{#BinDir}\voxprint-audiobook-ui.exe"; DestDir: "{app}\bin"; Flags: ignoreversion
Source: "{#Root}\app\mdl.json"; DestDir: "{app}\share\voxprint-audiobook"; Flags: ignoreversion
Source: "{#Root}\app\voices.json"; DestDir: "{app}\share\voxprint-audiobook"; Flags: ignoreversion
Source: "{#Root}\app\mdl.json"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Root}\worker\voxprint_audiobook_worker\*"; DestDir: "{app}\share\worker\voxprint_audiobook_worker"; Excludes: "__pycache__"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#Root}\worker\pyproject.toml"; DestDir: "{app}\share\worker"; Flags: ignoreversion
Source: "{#Root}\worker\README.md"; DestDir: "{app}\share\worker"; Flags: ignoreversion
Source: "{#Root}\scripts\worker-env.ps1"; DestDir: "{app}\scripts"; Flags: ignoreversion
Source: "{#Root}\scripts\windows-post-install.ps1"; DestDir: "{app}\scripts"; Flags: ignoreversion
Source: "{#Root}\scripts\split_recording.py"; DestDir: "{app}\scripts"; Flags: ignoreversion
Source: "{#Root}\docs\recording-scripts\*.txt"; DestDir: "{app}\docs\recording-scripts"; Flags: ignoreversion
Source: "{#Root}\docs\recording-scripts\*.pdf"; DestDir: "{app}\docs\recording-scripts"; Flags: ignoreversion
Source: "{#Root}\docs\recording-scripts\README.md"; DestDir: "{app}\docs\recording-scripts"; Flags: ignoreversion
Source: "{#UvExe}"; DestDir: "{app}\tools"; Flags: ignoreversion
Source: "{#Root}\LICENSE"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "{#Root}\NOTICE"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "{#Root}\target\installer-tools\THIRD_PARTY_NOTICES.txt"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "{#Root}\target\installer-tools\EULA.txt"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "{#Root}\licenses\*"; DestDir: "{app}\docs\licenses"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\bin\voxprint-audiobook-ui.exe"
Name: "{group}\Recording scripts"; Filename: "{app}\docs\recording-scripts"
Name: "{group}\{cm:UninstallProgram,{#AppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\bin\voxprint-audiobook-ui.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Environment"; ValueType: expandsz; ValueName: "Path"; ValueData: "{olddata};{app}\bin"; Tasks: addpath; Check: NeedsAddPath(ExpandConstant('{app}\bin'))

[Run]
Filename: "powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\scripts\windows-post-install.ps1"" -InstallDir ""{app}"" -Engine {code:EngineArg} -Models {code:ModelsArg} -Lang {code:LangArg} -Version {#AppVersion} -PauseOnError"; StatusMsg: "{cm:SettingUp}"; Flags: waituntilterminated
Filename: "{app}\bin\voxprint-audiobook-ui.exe"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent unchecked

[UninstallRun]
Filename: "{app}\share\worker\.venv\Scripts\voxprint-mdl.exe"; Parameters: "unregister --app audiobook-builder"; Flags: runhidden skipifdoesntexist; RunOnceId: "UnregisterMdl"

[UninstallDelete]
Type: filesandordirs; Name: "{app}\share\worker"
Type: filesandordirs; Name: "{app}\tools"

[Code]
function EngineArg(Param: String): String;
begin
  if WizardIsTaskSelected('engine_cuda') then Result := 'cuda'
  else if WizardIsTaskSelected('engine_cpu') then Result := 'cpu'
  else Result := 'none';
end;

function ModelsArg(Param: String): String;
begin
  Result := '';
  if WizardIsTaskSelected('model_base') then Result := 'base';
  if WizardIsTaskSelected('model_ru') then
  begin
    if Result <> '' then Result := Result + ',';
    Result := Result + 'ru';
  end;
  if Result = '' then Result := 'none';
end;

function LangArg(Param: String): String;
begin
  if ActiveLanguage = 'russian' then Result := 'ru' else Result := 'en';
end;

function NeedsAddPath(Param: String): Boolean;
var
  OrigPath: String;
begin
  if not RegQueryStringValue(HKEY_CURRENT_USER, 'Environment', 'Path', OrigPath) then
  begin
    Result := True;
    exit;
  end;
  Result := Pos(';' + Uppercase(Param) + ';', ';' + Uppercase(OrigPath) + ';') = 0;
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpFinished then
    WizardForm.FinishedLabel.Caption := WizardForm.FinishedLabel.Caption + #13#10#13#10 + CustomMessage('KeepNote');
end;
