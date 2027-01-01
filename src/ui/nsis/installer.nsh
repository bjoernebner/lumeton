# electron-builder copies the installer to this folder for automatic updates and never removes it.
# Lumeton has no automatic updates.
!macro customInstall
  RMDir /r "$LOCALAPPDATA\${APP_PACKAGE_NAME}-updater"
!macroend
