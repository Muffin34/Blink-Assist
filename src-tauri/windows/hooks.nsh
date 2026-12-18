; Installer hooks (SPEC.md 8). Tauri's own uninstaller removes the per-user Run value and,
; when "Delete the application data" is ticked, the WebView2 folder named after the bundle
; id. The history database lives in %LOCALAPPDATA%\BlinkAssist, so it is removed here too.

!macro NSIS_HOOK_POSTUNINSTALL
  ; Task Manager's Startup tab keeps its own record of the entry; drop it with the entry.
  ; An update keeps the entry, so it keeps the record too (the user may have turned it off).
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "${PRODUCTNAME}"
  ${EndIf}
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    RmDir /r "$LOCALAPPDATA\BlinkAssist"
  ${EndIf}
!macroend

; A tray app needs no desktop shortcut: the Finish page offers one, unticked. (A silent
; install still makes one, as Tauri's installer always does.)
!macro NSIS_HOOK_PREFINISHPAGE
  !define MUI_FINISHPAGE_SHOWREADME_NOTCHECKED
!macroend
