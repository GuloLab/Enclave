$S = 'C:\app\Spike.exe'; [Console]::OutputEncoding = [Text.Encoding]::UTF8
Say '# structure'; Say (& $S dump)
Say '# zones visibles quand le bureau est montré'; Say (& $S showdesktop-test)
Say '# masquage des icônes natives'; & $S icons-save C:\out\icones.json | Out-Null; Say (& $S hide-test C:\out\icones.json); Say (& $S crash-test C:\out\icones.json)
Say '# redémarrage de l''Explorateur'; Say (& $S explorer-test 10)
Say '# exclusion des captures'; Say (& $S capture-test)
Say '# bascule du bureau, témoin sans zones puis avec zones'
foreach ($m in 'sans', 'zones') { Say (& $S control $m 25 700) }
Shot 'fin.png'
