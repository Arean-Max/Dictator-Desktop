Unicode True
!include "MUI2.nsh"

!ifndef VERSION
  !define VERSION "0.1.0"
!endif

!define APP_NAME "Dictator Desktop"
!define APP_EXE "dictator-desktop.exe"
!define CLI_EXE "dictator.exe"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\DictatorDesktop"

Name "${APP_NAME} ${VERSION}"
OutFile "..\..\dist\dictator-desktop-v${VERSION}-windows-x64-setup.exe"
InstallDir "$PROGRAMFILES64\Dictator Desktop"
InstallDirRegKey HKLM "Software\DictatorDesktop" "InstallDir"
RequestExecutionLevel admin
SetCompressor /SOLID lzma

!define MUI_ICON "..\assets\dictator-desktop.ico"
!define MUI_UNICON "..\assets\dictator-desktop.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Launch Dictator Desktop"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "..\..\LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Russian"

Section "Dictator Desktop (Required)" SecMain
  SectionIn RO
  SetOutPath "$INSTDIR"

  File "..\..\target\release\${APP_EXE}"
  File "..\..\target\release\${CLI_EXE}"
  File "..\..\LICENSE"
  File "..\..\README.md"
  File "..\assets\dictator-desktop.ico"

  WriteUninstaller "$INSTDIR\Uninstall.exe"

  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\Dictator.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\dictator-desktop.ico" 0
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\Uninstall Dictator.lnk" "$INSTDIR\Uninstall.exe" "" "$INSTDIR\dictator-desktop.ico" 0
  CreateShortCut "$DESKTOP\Dictator.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\dictator-desktop.ico" 0

  WriteRegStr HKLM "Software\DictatorDesktop" "InstallDir" "$INSTDIR"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "Publisher" "Arean-Max"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "UninstallString" "$\"$INSTDIR\Uninstall.exe$\""
  WriteRegStr HKLM "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\dictator-desktop.ico"
  WriteRegDWORD HKLM "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINSTALL_KEY}" "NoRepair" 1

  nsExec::ExecToLog "powershell.exe -NoProfile -ExecutionPolicy Bypass -Command $\"& { $$d = '$INSTDIR'; $$p = [Environment]::GetEnvironmentVariable('Path', 'User'); if (($$p -split ';') -notcontains $$d) { [Environment]::SetEnvironmentVariable('Path', ((@(($$p -split ';') | Where-Object { $$_ }) + $$d) -join ';'), 'User') } }$\""
SectionEnd

Section "Uninstall"
  nsExec::ExecToLog "powershell.exe -NoProfile -ExecutionPolicy Bypass -Command $\"& { $$d = '$INSTDIR'; $$p = [Environment]::GetEnvironmentVariable('Path', 'User'); [Environment]::SetEnvironmentVariable('Path', (($$p -split ';') | Where-Object { $$_ -and $$_ -ne $$d }) -join ';', 'User') }$\""

  Delete "$DESKTOP\Dictator.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\Dictator.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\Uninstall Dictator.lnk"
  RMDir "$SMPROGRAMS\${APP_NAME}"

  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\${CLI_EXE}"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\dictator-desktop.ico"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  DeleteRegKey HKLM "${UNINSTALL_KEY}"
  DeleteRegKey HKLM "Software\DictatorDesktop"
SectionEnd
