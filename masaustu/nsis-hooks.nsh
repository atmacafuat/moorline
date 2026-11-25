; Kurulum bitince "Moorline'ı çalıştır" kutusu varsayılan olarak işaretsiz (uygulama kendiliğinden açılmasın).
!define MUI_FINISHPAGE_RUN_NOTCHECKED

; İlk kullanımda indirilen ffmpeg (masaustu/src/ffmpeg.rs) kurulum listesinde yok: kaldırmada silinir,
; güncellemede (/UPDATE) kalır ki her sürümde 66 MB yeniden inmesin.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    RMDir /r "$INSTDIR\pc\ffmpeg"
    RMDir /r "$INSTDIR\pc\ffmpeg.yeni"
  ${EndIf}
!macroend
