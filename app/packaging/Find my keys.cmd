@echo off
rem Looks for RS's keys in the modding tools on this PC and saves them for the quickRS beside this file.
set "QUICKRS_DATA=%~dp0quickRS Data"
if not exist "%QUICKRS_DATA%" mkdir "%QUICKRS_DATA%"
"%~dp0quickrs-cli.exe" keys --find --save
echo.
echo If keys were found, start quickRS again to read your songs.
pause
