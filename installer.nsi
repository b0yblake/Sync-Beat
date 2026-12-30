Unicode true
Target x86-unicode
!include "MUI2.nsh"
!include "LogicLib.nsh"
!define VERSION "0.8.0"
!define APPKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\SyncBeat"
Name "SyncBeat ${VERSION}"
OutFile "SyncBeat-Setup-${VERSION}-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\SyncBeat"
RequestExecutionLevel user
ManifestDPIAware true
SetCompressor /SOLID lzma
BrandingText "SyncBeat ${VERSION}"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "SyncBeat"
VIAddVersionKey "FileDescription" "SyncBeat Windows x64"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Copyright (c) 2026 b0yblake"
!define MUI_ICON "assets\syncbeat.ico"
!define MUI_UNICON "assets\syncbeat.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "assets\setup.bmp"
!define MUI_WELCOMEPAGE_TITLE "SyncBeat ${VERSION}"
!define MUI_WELCOMEPAGE_TEXT "$(Welcome)"
!define MUI_FINISHPAGE_TITLE "$(Done)"
!define MUI_FINISHPAGE_TEXT "$(Next)"
!define MUI_FINISHPAGE_RUN "$INSTDIR\SyncBeat.exe"
!define MUI_FINISHPAGE_RUN_TEXT "$(Open)"
!define MUI_FINISHPAGE_NOREBOOTSUPPORT
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
; The language of Windows. If it is neither of the two, the first one here.
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Vietnamese"
LangString Welcome ${LANG_ENGLISH} "Hear the same music on several Bluetooth headphones or speakers.$\r$\n$\r$\nClick Install to start. If SyncBeat is open, it will be closed for you."
LangString Welcome ${LANG_VIETNAMESE} "Nghe cùng một bản nhạc trên nhiều tai nghe hoặc loa Bluetooth.$\r$\n$\r$\nBấm Cài đặt để bắt đầu. Nếu SyncBeat đang mở, bộ cài sẽ tự đóng ứng dụng."
LangString Done ${LANG_ENGLISH} "SyncBeat is installed"
LangString Done ${LANG_VIETNAMESE} "Đã cài xong"
LangString Next ${LANG_ENGLISH} "Connect your headphones or speakers to Windows, then open SyncBeat."
LangString Next ${LANG_VIETNAMESE} "Kết nối các tai nghe hoặc loa với Windows, rồi mở SyncBeat."
LangString Open ${LANG_ENGLISH} "Open SyncBeat now"
LangString Open ${LANG_VIETNAMESE} "Mở SyncBeat ngay"

; Windows keeps the file of a running program locked. So a running SyncBeat is closed the
; way its user would do it, and gets a moment to fade out.
!macro CloseApp
  FindWindow $0 "Zed::Window" "SyncBeat"
  ${If} $0 <> 0
    SendMessage $0 ${WM_CLOSE} 0 0 /TIMEOUT=3000
  ${EndIf}
  ${For} $1 1 50
    ClearErrors
    Delete "$INSTDIR\SyncBeat.exe"
    ${IfNot} ${Errors}
      ${ExitFor}
    ${EndIf}
    Sleep 100
  ${Next}
!macroend

Section
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  !insertmacro CloseApp
  File "SyncBeat.exe"
  File "User-guide.txt"
  File "Huong-dan.txt"
  File "/oname=LICENSE.txt" "LICENSE"
  File "THIRD-PARTY.txt"
  ; Left by older versions.
  Delete "$INSTDIR\Bao-cao-0.5.md"
  Delete "$INSTDIR\Bao-cao-0.6.md"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\SyncBeat.lnk" "$INSTDIR\SyncBeat.exe"
  WriteRegStr HKCU "${APPKEY}" "DisplayName" "SyncBeat"
  WriteRegStr HKCU "${APPKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${APPKEY}" "DisplayIcon" "$INSTDIR\SyncBeat.exe"
  WriteRegStr HKCU "${APPKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${APPKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${APPKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${APPKEY}" "NoRepair" 1
SectionEnd
Section "Uninstall"
  SetShellVarContext current
  !insertmacro CloseApp
  Delete "$SMPROGRAMS\SyncBeat.lnk"
  Delete "$INSTDIR\User-guide.txt"
  Delete "$INSTDIR\Huong-dan.txt"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\THIRD-PARTY.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$LOCALAPPDATA\SyncBeat\settings.json"
  Delete "$LOCALAPPDATA\SyncBeat\log.txt"
  Delete "$LOCALAPPDATA\SyncBeat\log-old.txt"
  ; Written by versions before 0.7.
  Delete "$LOCALAPPDATA\SyncBeat\levels.json"
  Delete "$LOCALAPPDATA\SyncBeat\sessions.csv"
  Delete "$LOCALAPPDATA\SyncBeat\previous.csv"
  RMDir "$LOCALAPPDATA\SyncBeat"
  DeleteRegKey HKCU "${APPKEY}"
SectionEnd
