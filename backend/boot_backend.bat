@echo off
cd /d "%~dp0"
if not exist venv\Scripts\activate.bat (echo [formrig] backend venv missing, run backend\oc_install.bat & exit /b 1)
call venv\Scripts\activate.bat
if "%FORMRIG_PORT%"=="" set "FORMRIG_PORT=8270"
python formrig_engine.py
