; Kurulum bitince "Moorline'ı çalıştır" kutusu varsayılan olarak işaretsiz (uygulama kendiliğinden açılmasın).
!define MUI_FINISHPAGE_RUN_NOTCHECKED

; İlk kullanımda indirilen ffmpeg ve yt-dlp (masaustu/src/ffmpeg.rs) kurulum listesinde yok: kaldırmada silinir,
; güncellemede (/UPDATE) kalır ki her sürümde yeniden inmesin.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    RMDir /r "$INSTDIR\pc\ffmpeg"
    RMDir /r "$INSTDIR\pc\ffmpeg.yeni"
    RMDir /r "$INSTDIR\pc\yt-dlp"
  ${EndIf}
!macroend
