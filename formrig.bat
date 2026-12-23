@echo off
setlocal
if not defined FORMRIG_CALLER_DIR set "FORMRIG_CALLER_DIR=%cd%"
cd /d "%~dp0"
set "CMD=%~1"
if "%CMD%"=="" set "CMD=boot"
shift
if /i "%CMD%"=="mcp" goto :mcp
if /i "%CMD%"=="--mcp" goto :mcp
if /i "%CMD%"=="run" if /i "%~1"=="mcp" ( shift & goto :mcp )
if /i "%CMD%"=="boot" ( call setup\boot_all.bat & goto :done )
if /i "%CMD%"=="dev" ( call setup\boot_all.bat & goto :done )
if /i "%CMD%"=="install" ( call setup\install_all.bat & goto :done )
if /i "%CMD%"=="install-desktop" ( call setup\install_desktop.bat & goto :done )
if /i "%CMD%"=="backend" ( call setup\boot_backend.bat & goto :done )
if /i "%CMD%"=="frontend" ( call setup\boot_frontend.bat & goto :done )
if /i "%CMD%"=="build" ( call setup\build_frontend.bat & goto :done )
if /i "%CMD%"=="freeze" ( call setup\freeze_backend.bat & goto :done )
if /i "%CMD%"=="test" ( call setup\test.bat %1 & goto :done )
if /i "%CMD%"=="app" ( call build_app.bat %1 %2 %3 & goto :done )
if /i "%CMD%"=="agents" ( python -I setup\agents.py %1 %2 %3 %4 & goto :done )
if /i "%CMD%"=="desktop" goto :desktop
if /i "%CMD%"=="engine" goto :engine
if /i "%CMD%"=="motion" ( python -I setup\form3d_motion.py %2 & goto :done )
if /i "%CMD%"=="help" ( call :usage & set "RC=0" & goto :done )
if /i "%CMD%"=="serve" goto :bashonly
if /i "%CMD%"=="i18n" goto :bashonly
if /i "%CMD%"=="doctor" goto :bashonly
if /i "%CMD%"=="clean" goto :bashonly
echo [formrig] unknown command: %CMD%
call :usage
set "RC=2"
goto :done

:desktop
set "SUB=%~1"
if "%SUB%"=="" set "SUB=dev"
shift
set "REST="
:collect
if "%~1"=="" goto :collected
set REST=%REST% "%~1"
shift
goto :collect
:collected
if /i "%SUB%"=="build" ( call setup\desktop_build.bat %REST% & goto :done )
if /i "%SUB%"=="dev" ( call setup\desktop_dev.bat %REST% & goto :done )
echo [formrig] unknown desktop command: %SUB%
set "RC=2"
goto :done

:mcp
if not exist backend\venv\Scripts\python.exe ( echo [formrig] backend venv missing, run formrig.bat install 1>&2 & set "RC=1" & goto :done )
cd backend
venv\Scripts\python.exe formrig_engine.py run mcp %1 %2 %3
goto :done

:engine
set "SUB=%~1"
if "%SUB%"=="" set "SUB=build"
if /i "%SUB%"=="build" ( call setup\engine_build.bat & goto :done )
if /i "%SUB%"=="fetch" ( python -I setup\form3d.py %2 & goto :done )
goto :bashonly

:bashonly
echo [formrig] "%CMD%" is a bash command. Open Git Bash in this folder and run: ./formrig %CMD% %1 %2 %3
set "RC=2"
goto :done

:usage
echo formrig.bat [command]
echo   boot ^| install ^| install-desktop ^| backend ^| frontend ^| build ^| freeze
echo   engine build ^| engine fetch ^| motion fetch ^| desktop dev ^| desktop build [--config FILE] ^| app ^| help
echo   test [interface^|engine^|native]  run the tests, all three layers when no layer is given
echo   agents install^|sync  set up Claude Code, Codex, Cursor and Antigravity to rig characters in plain language (install), or refresh the skills (sync)
echo   run mcp [--check]  the MCP server on standard input and output; --check prints its name, version and tool count
echo   serve, i18n, doctor, clean and engine check run from Git Bash: ./formrig
exit /b 0

:done
if not defined RC set "RC=%ERRORLEVEL%"
endlocal & exit /b %RC%
