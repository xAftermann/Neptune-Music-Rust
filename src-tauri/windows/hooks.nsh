; Neptune Music kurulum kancaları.
; Kullanıcı verileri %APPDATA%\neptune-music altında kalır; burada yalnızca program dosyaları ve kısayollara dokunulur.

!define NEPTUNE_OLD_DIR "$LOCALAPPDATA\Programs\neptune-music"
!define NEPTUNE_OLD_UNINSTALLER "Uninstall Neptune Music.exe"

!macro NSIS_HOOK_PREINSTALL
  ; Eski Electron sürümü açıksa kapat, sağlam kaldırıcısı varsa verileri koruyarak kaldır.
  nsExec::Exec '"$SYSDIR\taskkill.exe" /IM "Neptune Music.exe" /T /F'
  Sleep 250
  ${If} ${FileExists} "${NEPTUNE_OLD_DIR}\${NEPTUNE_OLD_UNINSTALLER}"
    ClearErrors
    ExecWait '"${NEPTUNE_OLD_DIR}\${NEPTUNE_OLD_UNINSTALLER}" /S /KEEP_APP_DATA _?=${NEPTUNE_OLD_DIR}'
    ClearErrors
    Delete "${NEPTUNE_OLD_DIR}\${NEPTUNE_OLD_UNINSTALLER}"
    RMDir "${NEPTUNE_OLD_DIR}"
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; Eski sürümün kısayolları yeni uygulamayı açsın; sessiz güncellemede de masaüstü kısayolu korunur.
  CreateShortCut "$DESKTOP\Neptune Music.lnk" "$INSTDIR\Neptune Music.exe" "" "$INSTDIR\Neptune Music.exe" 0
  CreateShortCut "$SMPROGRAMS\Neptune Music.lnk" "$INSTDIR\Neptune Music.exe" "" "$INSTDIR\Neptune Music.exe" 0
  Delete "$SMPROGRAMS\Neptune Music\Neptune Music.lnk"
  RMDir "$SMPROGRAMS\Neptune Music"
  ${If} ${FileExists} "$PROFILE\Desktop\Neptune Music.lnk"
    CreateShortCut "$PROFILE\Desktop\Neptune Music.lnk" "$INSTDIR\Neptune Music.exe" "" "$INSTDIR\Neptune Music.exe" 0
  ${EndIf}
  ${If} ${FileExists} "$PROFILE\OneDrive\Desktop\Neptune Music.lnk"
    CreateShortCut "$PROFILE\OneDrive\Desktop\Neptune Music.lnk" "$INSTDIR\Neptune Music.exe" "" "$INSTDIR\Neptune Music.exe" 0
  ${EndIf}
  ; Otomatik başlatma açıksa bir sonraki oturumda eski sürüm değil, bu kurulum açılır.
  ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "com.neptune.music"
  ${If} $0 != ""
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "com.neptune.music" '"$INSTDIR\Neptune Music.exe" --hidden'
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  Delete "$DESKTOP\Neptune Music.lnk"
  Delete "$SMPROGRAMS\Neptune Music.lnk"
  Delete "$PROFILE\Desktop\Neptune Music.lnk"
  Delete "$PROFILE\OneDrive\Desktop\Neptune Music.lnk"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "com.neptune.music"
!macroend
