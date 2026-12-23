; EpiscoPresenter used to carry a spare copy of the planning program.
!macro NSIS_HOOK_POSTINSTALL
  Delete "$INSTDIR\episco-planner.exe"
!macroend
