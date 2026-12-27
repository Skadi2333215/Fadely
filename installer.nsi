Unicode true
RequestExecutionLevel user
Name "Fadely"
OutFile "dist\Fadely-1.2.4-x64-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Fadely"
Icon "assets\Fadely.ico"
UninstallIcon "assets\Fadely.ico"
SetCompressor /SOLID lzma
AutoCloseWindow true
Var Answer
ShowInstDetails nevershow
ShowUninstDetails nevershow
VIProductVersion 1.2.4.0
VIAddVersionKey "ProductName" "Fadely"
VIAddVersionKey "FileDescription" "Fadely Setup"
VIAddVersionKey "FileVersion" "1.2.4"
VIAddVersionKey "LegalCopyright" "Fadely"
Page instfiles

UninstPage instfiles
LoadLanguageFile "${NSISDIR}\Contrib\Language files\English.nlf"
LoadLanguageFile "${NSISDIR}\Contrib\Language files\SimpChinese.nlf"
LangString QuitFirst 1033 "Quit Fadely before continuing."
LangString QuitFirst 2052 "请先退出 Fadely 再继续。"
LangString SetupError 1033 "Could not open Fadely setup."
LangString SetupError 2052 "无法启动 Fadely 设置窗口。"
LangString RemoveError 1033 "Could not remove Fadely. Close any apps using it and try again."
LangString RemoveError 2052 "无法移除 Fadely，请关闭占用程序后再试。"

!macro DisplayLanguage
  System::Call 'kernel32::GetUserDefaultUILanguage() i.r0'
  IntOp $0 $0 & 1023
  StrCpy $LANGUAGE 1033
  StrCmp $0 4 0 +2
  StrCpy $LANGUAGE 2052
!macroend
!define ARP "Software\Microsoft\Windows\CurrentVersion\Uninstall\Fadely"
!define RUN "Software\Microsoft\Windows\CurrentVersion\Run"

!define MUI "Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache"
!macro removeMui path
  DeleteRegValue HKCU "${MUI}" "${path}.FriendlyAppName"
  DeleteRegValue HKCU "${MUI}" "${path}.ApplicationCompany"
!macroend

!macro stop
  FindWindow $0 "Fadely.Tray.1"
  StrCmp $0 0 stopped
  SendMessage $0 16 0 0 /TIMEOUT=1500
  Sleep 150
  FindWindow $0 "Fadely.Tray.1"
  StrCmp $0 0 stopped
  SendMessage $0 16 0 0 /TIMEOUT=1500
  Sleep 450
  FindWindow $0 "Fadely.Tray.1"
  StrCmp $0 0 stopped
  MessageBox MB_ICONSTOP "$(QuitFirst)" /SD IDOK
  Abort
  stopped:
!macroend

; The same Rust panel is embedded in both installers. Never run a dialog
; from the installed directory, which may still contain the previous version.
!macro prompt
  StrCpy $Answer "0"
  IfSilent accepted
  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  File /oname=FadelyPanel.exe "target\release\Fadely.exe"
  ClearErrors
  ExecWait '"$PLUGINSDIR\FadelyPanel.exe" $3' $Answer
  IfErrors failed
  SetRegView 64
  !insertmacro removeMui "$PLUGINSDIR\FadelyPanel.exe"
  ClearErrors
  StrCmp $Answer 0 accepted
  StrCmp $Answer 6 accepted
  SetErrorLevel 1
  Quit
  failed:
  MessageBox MB_ICONSTOP "$(SetupError)"
  Abort
  accepted:
  SetSilent silent
!macroend

Function .onInit
  !insertmacro DisplayLanguage
  SetRegView 64
  DeleteRegValue HKCU "${MUI}" "$EXEPATH.FriendlyAppName"
  ReadRegStr $1 HKCU "${ARP}" "DisplayVersion"
  StrCpy $3 "--install-ui"
  StrCmp $1 "" +2
  StrCpy $3 "--update-ui"
  !insertmacro prompt
FunctionEnd

Function un.onInit
  !insertmacro DisplayLanguage
  StrCpy $3 "--remove-ui"
  !insertmacro prompt
FunctionEnd

Section
  SetRegView 64
  ReadRegStr $1 HKCU "${ARP}" "DisplayVersion"
  !insertmacro stop
  SetOutPath "$INSTDIR"
  File "target\release\Fadely.exe"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  File /oname=Fadely-blue.ico "assets\Fadely.ico"
  CreateShortCut "$SMPROGRAMS\Fadely.lnk" "$INSTDIR\Fadely.exe" "" "$INSTDIR\Fadely-blue.ico" 0
  System::Call 'shell32::SHChangeNotify(i 0x2000, i 0x1005, w "$SMPROGRAMS\Fadely.lnk", p 0)'
  StrCmp $Answer 6 no_start
  StrCmp $1 "" enable
  ReadRegStr $2 HKCU "${RUN}" "Fadely"
  StrCmp $2 "" skip
  enable:
  WriteRegStr HKCU "${RUN}" "Fadely" '"$INSTDIR\Fadely.exe" --startup'
  Goto skip
  no_start:
  DeleteRegValue HKCU "${RUN}" "Fadely"
  skip:
  WriteRegStr HKCU "${ARP}" "DisplayName" "Fadely"
  WriteRegStr HKCU "${ARP}" "DisplayIcon" "$INSTDIR\Fadely-blue.ico"
  WriteRegStr HKCU "${ARP}" "DisplayVersion" "1.2.4"
  WriteRegStr HKCU "${ARP}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${ARP}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegStr HKCU "${ARP}" "InstallLocation" "$INSTDIR"
  WriteRegDWORD HKCU "${ARP}" "NoModify" 1
  WriteRegDWORD HKCU "${ARP}" "NoRepair" 1
  Exec '"$INSTDIR\Fadely.exe"'
SectionEnd

!define TRAY "Control Panel\NotifyIconSettings"
!define STARTUP "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved"


Function un.RemoveTray
  StrCpy $0 0
  next:
    EnumRegKey $1 HKCU "${TRAY}" $0
    StrCmp $1 "" done
    ReadRegStr $2 HKCU "${TRAY}\$1" "ExecutablePath"
    StrCmp $2 "$INSTDIR\Fadely.exe" 0 keep
    ClearErrors
    DeleteRegKey HKCU "${TRAY}\$1"
    IfErrors keep next
  keep:
    IntOp $0 $0 + 1
    Goto next
  done:
FunctionEnd

Section "Uninstall"
  SetRegView 64
  !insertmacro stop
  Delete "$SMPROGRAMS\Fadely.lnk"
  ClearErrors
  Delete "$INSTDIR\Fadely.exe"
  IfErrors 0 removed
  MessageBox MB_ICONSTOP "$(RemoveError)" /SD IDOK
  Abort
  removed:
  Delete "$INSTDIR\Fadely-blue.ico"
  DeleteRegValue HKCU "${RUN}" "Fadely"
  DeleteRegValue HKCU "${STARTUP}\Run" "Fadely"
  DeleteRegValue HKCU "${STARTUP}\Run32" "Fadely"
  DeleteRegKey HKCU "${ARP}"
  DeleteRegKey HKCU "Software\Fadely"
  DeleteRegKey HKCU "Software\Classes\AppUserModelId\Skadi.Fadely"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\Skadi.Fadely"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\PushNotifications\Backup\Skadi.Fadely"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\RunNotification" "StartupTNotiFadely"
  Call un.RemoveTray
  ; Silent removal skips the prompt, so extract our own helper in both modes.
  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  File /oname=FadelyPanel.exe "target\release\Fadely.exe"
  ExecWait '"$PLUGINSDIR\FadelyPanel.exe" --uninstall-cache "$INSTDIR" "$SMPROGRAMS\Fadely.lnk"'
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\FeatureUsage\AppSwitched" "$PLUGINSDIR\FadelyPanel.exe"
  !insertmacro removeMui "$PLUGINSDIR\FadelyPanel.exe"
  !insertmacro removeMui "$INSTDIR\Fadely.exe"
  !insertmacro removeMui "$INSTDIR\Uninstall.exe"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  RMDir "$LOCALAPPDATA\Fadely\Pending"
  RMDir "$LOCALAPPDATA\Fadely"
SectionEnd
