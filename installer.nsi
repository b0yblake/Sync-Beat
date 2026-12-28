Unicode true
Target x86-unicode
!include "MUI2.nsh"
!define APPKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\SyncBeat"
Name "SyncBeat 0.6.0"
OutFile "SyncBeat-Setup-0.6.0-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\SyncBeat"
RequestExecutionLevel user
SetCompressor /SOLID lzma
VIProductVersion "0.6.0.0"
VIAddVersionKey "ProductName" "SyncBeat"
VIAddVersionKey "FileDescription" "SyncBeat Windows x64"
VIAddVersionKey "FileVersion" "0.6.0"
VIAddVersionKey "LegalCopyright" "SyncBeat 2026"
!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Vietnamese"
Section
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  File "SyncBeat.exe"
  File "Huong-dan.txt"
  File "Bao-cao-0.6.md"
  File "THIRD-PARTY.txt"
  Delete "$INSTDIR\Bao-cao-0.5.md" ; left by 0.5.x
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\SyncBeat.lnk" "$INSTDIR\SyncBeat.exe"
  WriteRegStr HKCU "${APPKEY}" "DisplayName" "SyncBeat"
  WriteRegStr HKCU "${APPKEY}" "DisplayVersion" "0.6.0"
  WriteRegStr HKCU "${APPKEY}" "DisplayIcon" "$INSTDIR\SyncBeat.exe"
  WriteRegStr HKCU "${APPKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${APPKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${APPKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${APPKEY}" "NoRepair" 1
SectionEnd
Section "Uninstall"
  SetShellVarContext current
  Delete "$SMPROGRAMS\SyncBeat.lnk"
  Delete "$INSTDIR\SyncBeat.exe"
  Delete "$INSTDIR\Huong-dan.txt"
  Delete "$INSTDIR\Bao-cao-0.6.md"
  Delete "$INSTDIR\THIRD-PARTY.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${APPKEY}"
SectionEnd
