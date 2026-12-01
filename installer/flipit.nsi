; Flipit installer: per-user, no admin rights.
; Build: makensis /DVERSION=1.2.3 installer\flipit.nsi  (after cargo build --release)
Unicode true
!ifndef VERSION
  !define VERSION "0.0.0"
!endif
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Flipit"

Name "Flipit"
OutFile "..\target\Flipit-Setup-${VERSION}.exe"
InstallDir "$LOCALAPPDATA\Programs\Flipit"
RequestExecutionLevel user
SetCompressor /SOLID lzma

!include "MUI2.nsh"
!define MUI_ICON "..\assets\flipit.ico"
!define MUI_UNICON "..\assets\flipit.ico"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section
  SetOutPath "$INSTDIR"
  File "..\target\release\flipit.exe"
  ExecWait '"$INSTDIR\flipit.exe" --register'
  CreateShortCut "$SMPROGRAMS\Flipit.lnk" "$INSTDIR\flipit.exe"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  ; Shows Flipit in Settings > Apps.
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "Flipit"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINST_KEY}" "Publisher" "Feras Hania"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\flipit.exe"
  WriteRegStr HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  ExecWait '"$INSTDIR\flipit.exe" --unregister'
  Delete "$SMPROGRAMS\Flipit.lnk"
  Delete "$INSTDIR\flipit.exe"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINST_KEY}"
  ; Settings in %APPDATA%\Flipit are kept.
SectionEnd
