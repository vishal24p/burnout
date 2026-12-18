from pathlib import Path
import json
import re

root = Path(__file__).resolve().parents[1]
ui = root / 'ui'
routes = json.loads((root / 'design/routes.json').read_text())
(ui / 'screens').mkdir(parents=True, exist_ok=True)
(ui / 'routes.js').write_text('window.burnoutRoutes=' + json.dumps(routes) + ';\n')
for number in routes.values():
    text = (root / 'design' / f'{number}.html').read_text()
    text = text.replace('<head>', '<head><meta charset="UTF-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Burnout</title><link rel="icon" href="../assets/burnout-logo.svg"><script src="../routes.js"></script><script src="../app.js"></script>', 1)
    text = text.replace('</head>', '<style>.burnout-native body > div:has(+ .window-shell){display:none!important}.burnout-native .window-shell{height:100dvh!important}</style></head>', 1)
    text = re.sub(r'<svg\b(?=[^>]*aria-label="burnout logo")[^>]*>.*?</svg>',
                  '<img src="../assets/burnout-logo.svg" alt="Burnout logo" width="36" height="36" style="display:block;flex:none">',
                  text, flags=re.DOTALL|re.IGNORECASE)
    text = re.sub(r'<link[^>]+fonts\.googleapis\.com[^>]*>', '<link rel="stylesheet" href="../fonts/geist.css">', text)
    text = re.sub(r'<link[^>]+api\.fontshare\.com[^>]*>', '<script>window.burnout.loadSwitzer()</script>', text)
    if number in {'01', '02', '03', '04', '05', '07', '08', '09', '10'}:
        text = text.replace('(function app(){\nconst {projects,view,projectIndex}=window.demo;', '(async function app(){\nconst {projects,view,projectIndex}=await burnout.setup(window.demo);')
        text = text.replace('let start="2026-11-24",end="2026-11-30"', 'let start=burnout.boundary("2026-11-24",6),end=burnout.boundary("2026-11-30",0)')
        text = text.replace('fmt=v=>v.toFixed(2)', 'fmt=v=>burnout.live?String.fromCodePoint(8212):v.toFixed(2)')
        for date, days in [('2026-11-24',6),('2026-11-30',0),('2026-11-01',29),('2026-09-02',89),('2025-12-01',364)]:
            text = text.replace(f'="{date}";', f'=burnout.boundary("{date}",{days});')
        text = text.replace('k>"2026-11-30"', 'k>burnout.boundary("2026-11-30",0)')
        text = text.replace('month<new Date(2026,10,1)', 'month<new Date(burnout.boundary("2026-11-30",0)+"T12:00:00")')
        text = text.replace('month=new Date(2026,10,1);calRender()', 'month=new Date(draftEnd+"T12:00:00");month.setDate(1);calRender()')
        text = text.replace('function directory(){', 'function directory(){if(burnout.live){burnout.directory(projects,visible,sum,allrows,tok);return;}')
        text = text.replace('const liveTimer=setInterval(previewTick,1800)', 'const liveTimer=burnout.live?null:setInterval(previewTick,1800)')
        if number in {'01','08'}:
            text = text.replace('tokens,credits,count:bucket.length', 'tokens,credits:burnout.live?tokens:credits,count:bucket.length')
            text = text.replace('unitLabel+" · Est. credits"', 'unitLabel+(burnout.live?" · Recorded tokens":" · Est. credits")')
            text = text.replace("'+unitLabel+' estimated credits", "'+unitLabel+(burnout.live?' recorded tokens':' estimated credits')+'")
            text = text.replace("fmt(d.credits)+' estimated credits, '", "(burnout.live?tok(d.tokens)+' recorded tokens':fmt(d.credits)+' estimated credits')+', '")
            text = text.replace('$("#tip-credit").textContent=fmt(d.credits);', '$("#tip-credit").textContent=burnout.live?tok(d.tokens):fmt(d.credits);')
            text = text.replace('const first=tip.hidden;', 'if(burnout.live)tip.querySelector(".tip-row").hidden=true;const first=tip.hidden;')
        text = text.replace('render();\nif(window.demo.calendarOpen', 'render();\nburnout.watch(next=>{const selected=pick?.id; if(project){const fresh=next.find(p=>p.id===project.id);if(!fresh){location.replace("02.html");return;}project.sessions=fresh.sessions;pick=project.sessions.find(s=>s.id===selected)||null;}projects.splice(0,projects.length,...next);render();});\nif(window.demo.calendarOpen')
        text = text.replace('if(window.demo.calendarOpen&&', 'if(!burnout.live&&window.demo.calendarOpen&&')
        text = text.replace('(()=>{const d=document.getElementById("project-approval-dialog")', '(()=>{const d=document.getElementById("project-approval-dialog")')
    text = text.replace('window.burnoutProjectApproval.show({id:"research-tutor",name:"research-tutor"})','if(!burnout.live)window.burnoutProjectApproval.show({id:"research-tutor",name:"research-tutor"})')
    (ui / 'screens' / f'{number}.html').write_text(text)
