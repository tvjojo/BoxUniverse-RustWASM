@echo off
setlocal
REM Explicit clean. Never called automatically by build.bat.
echo Removing generated outputs...
if exist pkg rmdir /s /q pkg
if exist js\dist rmdir /s /q js\dist
if exist dist-demos rmdir /s /q dist-demos
if exist target rmdir /s /q target
echo Clean done.
endlocal
