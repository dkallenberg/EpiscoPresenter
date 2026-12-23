; EpiscoBulletin was called EpiscoPlanner until 0.3.2. Windows knows an
; installed app by its name, so the first installer with the new name would
; leave the old app beside the new one, and (when it runs as an update, which
; makes no shortcuts) leave only the old app's shortcuts. So, the first time:
; make the new shortcuts, then uninstall the old app. Services, the library
; and settings are kept: they belong to the app's identity
; (org.episcopresenter.planner), which has not changed.

!define OLD_UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\EpiscoPlanner"
Var NewName

!macro NSIS_HOOK_PREINSTALL
  ; Nothing installed under the new name yet?
  StrCpy $NewName 0
  ReadRegStr $0 HKCU "${UNINSTKEY}" "UninstallString"
  ${If} $0 == ""
    StrCpy $NewName 1
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ${If} $NewName = 1
  ${AndIfNot} ${FileExists} "$SMPROGRAMS\${PRODUCTNAME}.lnk"
    CreateShortcut "$SMPROGRAMS\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
  ${EndIf}

  ReadRegStr $0 HKCU "${OLD_UNINSTKEY}" "UninstallString"
  ${If} $0 != ""
    ; "C:\...\EpiscoPlanner\uninstall.exe", in quotes.
    StrCpy $1 $0 1
    ${If} $1 == '"'
      StrCpy $0 $0 -1 1
    ${EndIf}
    ${GetParent} $0 $1
    ${If} ${FileExists} "$0"
      ; Uninstalling would close the old app without asking. A running
      ; program can't be opened for writing.
      ${Do}
        ClearErrors
        ${IfNot} ${FileExists} "$1\EpiscoPlanner.exe"
          ${ExitDo}
        ${EndIf}
        FileOpen $2 "$1\EpiscoPlanner.exe" a
        ${IfNot} ${Errors}
          FileClose $2
          ${ExitDo}
        ${EndIf}
        MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "EpiscoPlanner is now EpiscoBulletin. Close EpiscoPlanner, then click Retry to remove the old app." /SD IDCANCEL IDRETRY +2
          StrCpy $0 ""
        ${If} $0 == ""
          ${ExitDo}
        ${EndIf}
      ${Loop}
      ${If} $0 != ""
        ${If} ${FileExists} "$DESKTOP\EpiscoPlanner.lnk"
        ${AndIfNot} ${FileExists} "$DESKTOP\${PRODUCTNAME}.lnk"
          CreateShortcut "$DESKTOP\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
        ${EndIf}
        ; _?= runs it in place, so ExecWait waits for it; it can't then
        ; delete itself.
        ExecWait '"$0" /S _?=$1'
        Delete "$0"
        RMDir "$1"
      ${EndIf}
    ${EndIf}
  ${EndIf}
!macroend
