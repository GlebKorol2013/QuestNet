; Registers QuestNet as a web browser so that it appears in
; Windows Settings -> Apps -> Default apps (http, https, .html).
!macro NSIS_HOOK_POSTINSTALL
  WriteRegStr SHCTX "Software\Clients\StartMenuInternet\QuestNet" "" "QuestNet"
  WriteRegStr SHCTX "Software\Clients\StartMenuInternet\QuestNet\DefaultIcon" "" "$INSTDIR\${MAINBINARYNAME}.exe,0"
  WriteRegStr SHCTX "Software\Clients\StartMenuInternet\QuestNet\shell\open\command" "" '"$INSTDIR\${MAINBINARYNAME}.exe"'
  WriteRegStr SHCTX "Software\Clients\StartMenuInternet\QuestNet\Capabilities" "ApplicationName" "QuestNet"
  WriteRegStr SHCTX "Software\Clients\StartMenuInternet\QuestNet\Capabilities" "ApplicationDescription" "QuestNet - browser"
  WriteRegStr SHCTX "Software\Clients\StartMenuInternet\QuestNet\Capabilities" "ApplicationIcon" "$INSTDIR\${MAINBINARYNAME}.exe,0"
  WriteRegStr SHCTX "Software\Clients\StartMenuInternet\QuestNet\Capabilities\URLAssociations" "http" "QuestNetURL"
  WriteRegStr SHCTX "Software\Clients\StartMenuInternet\QuestNet\Capabilities\URLAssociations" "https" "QuestNetURL"
  WriteRegStr SHCTX "Software\Clients\StartMenuInternet\QuestNet\Capabilities\FileAssociations" ".htm" "QuestNetHTML"
  WriteRegStr SHCTX "Software\Clients\StartMenuInternet\QuestNet\Capabilities\FileAssociations" ".html" "QuestNetHTML"
  WriteRegStr SHCTX "Software\RegisteredApplications" "QuestNet" "Software\Clients\StartMenuInternet\QuestNet\Capabilities"

  WriteRegStr SHCTX "Software\Classes\QuestNetURL" "" "QuestNet URL"
  WriteRegStr SHCTX "Software\Classes\QuestNetURL" "URL Protocol" ""
  WriteRegStr SHCTX "Software\Classes\QuestNetURL\DefaultIcon" "" "$INSTDIR\${MAINBINARYNAME}.exe,0"
  WriteRegStr SHCTX "Software\Classes\QuestNetURL\shell\open\command" "" '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'
  WriteRegStr SHCTX "Software\Classes\QuestNetHTML" "" "QuestNet HTML Document"
  WriteRegStr SHCTX "Software\Classes\QuestNetHTML\DefaultIcon" "" "$INSTDIR\${MAINBINARYNAME}.exe,0"
  WriteRegStr SHCTX "Software\Classes\QuestNetHTML\shell\open\command" "" '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend

; Update = old version is uninstalled, then the new one is installed. Deleting the registration in that moment makes
; Windows drop the user's "default browser" choice (it falls back to the previous browser), so keep it during updates.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegKey SHCTX "Software\Clients\StartMenuInternet\QuestNet"
    DeleteRegValue SHCTX "Software\RegisteredApplications" "QuestNet"
    DeleteRegKey SHCTX "Software\Classes\QuestNetURL"
    DeleteRegKey SHCTX "Software\Classes\QuestNetHTML"
  ${EndIf}
!macroend
