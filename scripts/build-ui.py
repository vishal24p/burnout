from pathlib import Path
import json
import re

root = Path(__file__).resolve().parents[1]
ui = root / 'ui'
routes = json.loads((root / 'design/routes.json').read_text())
(ui / 'screens').mkdir(parents=True, exist_ok=True)
(ui / 'routes.js').write_text('window.burnoutRoutes=' + json.dumps(routes) + ';\n')
titlebar = """<header class="burnout-titlebar" aria-label="Window controls">
<button type="button" class="burnout-sidebar-toggle" aria-label="Collapse sidebar" aria-controls="burnout-navigation" aria-expanded="true" title="Collapse sidebar"><svg width="20" height="20" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><rect x="3" y="3" width="14" height="14" rx="2"/><path d="M8 3v14"/></svg></button>
<div class="burnout-caption" data-tauri-drag-region><img src="../assets/burnout-logo.svg" alt="" width="22" height="22"><span class="meta">Burnout</span><span class="meta burnout-version" title="Running app version" hidden></span></div>
<button type="button" class="burnout-window-action" data-window-action="minimize" aria-label="Minimize" title="Minimize"><svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8.5h10" stroke="currentColor" stroke-width="1.5"/></svg></button>
<button type="button" class="burnout-window-action" data-window-action="maximize" aria-label="Maximize" title="Maximize"><svg data-maximize width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><rect x="3.5" y="3.5" width="9" height="9" fill="none" stroke="currentColor"/></svg><svg data-restore width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M5.5 5.5v-3h8v8h-3m-8-5h8v8h-8z" fill="none" stroke="currentColor"/></svg></button>
<button type="button" class="burnout-window-action" data-window-action="close" aria-label="Close" title="Close"><svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="m3.5 3.5 9 9m0-9-9 9" stroke="currentColor"/></svg></button>
</header>"""
for number in routes.values():
    text = (root / 'design' / f'{number}.html').read_text()
    text = text.replace('<head>', '<head><meta charset="UTF-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Burnout</title><link rel="icon" href="../assets/burnout-logo.svg"><script src="../routes.js"></script><script src="../app.js"></script>', 1)
    text = text.replace('</head>', '<link rel="stylesheet" href="../titlebar.css"></head>', 1)
    text, shell_count = re.subn(r'<div class="window-shell"[^>]*>', lambda match: match[0] + titlebar, text, count=1)
    assert shell_count == 1, f"missing workspace shell in screen {number}"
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
