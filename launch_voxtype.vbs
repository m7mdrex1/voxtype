Set WshShell = CreateObject("WScript.Shell")
Set fso = CreateObject("Scripting.FileSystemObject")
rootDir = fso.GetParentFolderName(WScript.ScriptFullName)
pythonw = rootDir & "\.venv\Scripts\pythonw.exe"
runScript = rootDir & "\run.py"
WshShell.CurrentDirectory = rootDir
WshShell.Run """" & pythonw & """ """ & runScript & """", 0, False
