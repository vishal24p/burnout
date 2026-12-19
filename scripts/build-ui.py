from pathlib import Path
import json
import re
import shutil

root = Path(__file__).resolve().parents[1]
ui = root / 'ui'
# Keep the supplied dark artwork intact and generate the same mark on a light tile.
logo = (ui / 'assets/burnout-logo.svg').read_text(encoding='utf-8')
light_logo = re.sub(r'<metadata>.*?</metadata>', '', logo, flags=re.DOTALL)
light_logo = light_logo.replace('fill="url(#bg)"', 'fill="#f2e6e1"').replace('fill="url(#glow)"', 'fill="url(#glow)" opacity=".35"')
(ui / 'assets/burnout-logo-light.svg').write_text(light_logo, encoding='utf-8')
routes = json.loads((root / 'design/routes.json').read_text(encoding='utf-8'))
(ui / 'screens').mkdir(parents=True, exist_ok=True)
(ui / 'routes.js').write_text('window.burnoutRoutes=' + json.dumps(routes) + ';\n', encoding='utf-8')
def icon(name, size=20, attrs=''):
    return (f'<svg {attrs} width="{size}" height="{size}" viewBox="0 0 24 24" fill="none" '
            f'stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">'
            f'<use href="../assets/lucide.svg#{name}"/></svg>')

def window_action(action, label, artwork):
    return (f'<button type="button" class="burnout-window-action" data-window-action="{action}" '
            f'aria-label="{label}" title="{label}">{artwork}</button>')

titlebar = (
    '<header class="burnout-titlebar" aria-label="Window controls">'
    '<button type="button" class="burnout-sidebar-toggle" aria-label="Collapse sidebar" '
    'aria-controls="burnout-navigation" aria-expanded="true" title="Collapse sidebar">'
    + icon('panel-left') + '</button>'
    '<button type="button" class="burnout-account-button" popovertarget="burnout-account" '
    'aria-label="Account" aria-describedby="burnout-account-tooltip">' + icon('circle-user-round') + '</button>'
    '<span id="burnout-account-tooltip" role="tooltip">Account</span>'
    '<section id="burnout-account" popover aria-label="Account">'
    '<h2>Account</h2><div class="burnout-account-identity">'
    '<p class="burnout-account-name">Add your name</p>'
    '<button type="button" class="burnout-edit-name" aria-label="Edit name" title="Edit name">'
    + icon('pencil', 16) + '</button></div>'
    '<a class="burnout-account-settings" href="06.html">' + icon('settings', 16) + 'Settings</a>'
    '</section>'
    '<div class="burnout-caption" data-tauri-drag-region></div><div class="burnout-theme"></div>'
    '<button type="button" class="burnout-notifications-button" popovertarget="burnout-notifications" '
    'aria-label="Notifications" title="Notifications">' + icon('bell') + '</button>'
    '<section id="burnout-notifications" popover aria-label="Notifications">'
    '<h2>Notifications</h2><div class="burnout-notifications-center">'
    '<div class="burnout-notifications-symbol">' + icon('bell', 34) + '</div>'
    '<div aria-live="polite"><strong class="burnout-notice-summary">You&#39;re all caught up!</strong>'
    '<p class="burnout-notice-detail">Project approvals will appear here when they need your attention.</p></div>'
    '<a class="burnout-notice-projects" href="02.html" hidden>Review projects</a>'
    '</div></section>'
    + window_action('minimize', 'Minimize', icon('minus', 16))
    + window_action('maximize', 'Maximize', icon('square', 14, 'data-maximize') + icon('copy', 14, 'data-restore'))
    + window_action('close', 'Close', icon('x', 16))
    + '</header>'
)
theme_controller = re.search(r'<script id="sidebar-theme-menu-controller">.*?</script>',
                             (root / 'design/06.html').read_text(encoding='utf-8'), re.DOTALL)[0]

for number in routes.values():
    text = (root / 'design' / f'{number}.html').read_text(encoding='utf-8')
    text = text.replace('<head>', '<head><meta charset="UTF-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Burnout</title><link rel="icon" href="../assets/burnout-logo.svg"><script src="../routes.js"></script><script src="../status.js"></script><script src="../app.js"></script>', 1)
    text = text.replace('</head>', '<link rel="stylesheet" href="../titlebar.css"></head>', 1)
    text, shell_count = re.subn(r'<div class="window-shell"[^>]*>', lambda match: match[0] + titlebar, text, count=1)
    assert shell_count == 1, f"missing workspace shell in screen {number}"
    text = re.sub(r'<svg\b(?=[^>]*aria-label="burnout logo")[^>]*>.*?</svg>',
                  '<img src="../assets/burnout-logo.svg" alt="Burnout logo" width="36" height="36" style="display:block;flex:none">',
                  text, flags=re.DOTALL|re.IGNORECASE)
    for label, name in {'Overview': 'layout-grid', 'Projects': 'folder', 'Settings': 'settings'}.items():
        text = re.sub(r'(<a\b[^>]*aria-label="' + label + r'"[^>]*>)<svg\b[^>]*>.*?</svg>',
                      lambda m: m[1] + icon(name), text, count=1, flags=re.DOTALL)
    for cls, name in {'theme-dark': 'moon', 'theme-light': 'sun', 'theme-system': 'monitor',
                      'theme-check': 'check'}.items():
        text = re.sub(r'<svg class="' + cls + r'"[^>]*>.*?</svg>',
                      lambda m: icon(name, 16 if cls == 'theme-check' else 20, f'class="{cls}"'),
                      text, flags=re.DOTALL)
    for label, name in {'Light': 'sun', 'Dark': 'moon', 'System': 'monitor'}.items():
        text = re.sub(r'(data-theme-option="' + label + r'"[^>]*>)<svg\b[^>]*>.*?</svg>',
                      lambda m: m[1] + icon(name, 16, 'class="theme-option-icon"'),
                      text, count=1, flags=re.DOTALL)
    if 'id="sidebar-theme-menu-controller"' not in text:
        text = text.replace('</body>', theme_controller + '</body>', 1)
    if number in {'06', '23'}:
        text = text.replace('<h1>Settings</h1>', '<h1>Settings</h1><p class="meta burnout-version" hidden></p>', 1)
    if number == '40':
        text = text.replace('<p>Preview state only. No data was deleted.</p>', '<p id="history-preview-note">Preview state only. No data was deleted.</p><script>if(window.burnout.live)document.getElementById("history-preview-note").remove()</script>')
    if number == '02':
        empty_design = (root / 'design/16.html').read_text(encoding='utf-8')
        empty_section = re.search(r'<section class="state-placeholder".*?</section>', empty_design, re.DOTALL).group()
        empty_section = empty_section.replace('class="state-placeholder"', 'class="state-placeholder" id="no-monitored-projects" hidden')
        empty_css = empty_design[empty_design.index('.state-placeholder{'):empty_design.index('.state-caption{')]
        text = text.replace('</head>', '<style>' + empty_css + '#no-monitored-projects[hidden],#content > .project-row.head[hidden]{display:none!important}#no-monitored-projects{min-height:320px}</style></head>', 1)
        text = text.replace('<p id="project-empty"', empty_section + '<p id="project-empty"', 1)
    text = re.sub(r'<link[^>]+fonts\.googleapis\.com[^>]*>', '<link rel="stylesheet" href="../fonts/geist.css">', text)
    text = re.sub(r'<link[^>]+api\.fontshare\.com[^>]*>', '<script>window.burnout.loadSwitzer()</script>', text)
    if number in {'01', '02', '03', '04', '05', '07', '08', '09', '10'}:
        text = text.replace('(function app(){\nconst {projects,view,projectIndex}=window.demo;', '(async function app(){\nconst {projects,view,projectIndex}=await burnout.setup(window.demo);')
        text = text.replace('let start="2026-11-24",end="2026-11-30"', 'let start=burnout.boundary("2026-11-24",6),end=burnout.boundary("2026-11-30",0)')
        text = text.replace('fmt=v=>v.toFixed(2)', 'fmt=v=>Number.isFinite(v)?v.toFixed(2):String.fromCodePoint(8212)')
        text = text.replace('active+" running"', 'burnout.live?"Activity status unavailable":active+" running"')
        text = text.replace('ss.filter(s=>s.state==="Running").length+" running"', 'burnout.live?"Activity status unavailable":ss.filter(s=>s.state==="Running").length+" running"')
        text = text.replace('Based on local rates', 'OpenAI standard rates · 2026-12-18')
        text = text.replace('["Estimated credits",fmt(pc),"Project total"]', '["Estimated credits",fmt(pc),burnout.live?"OpenAI standard rates · 2026-12-18":"Project total"]')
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
            text = text.replace('const first=tip.hidden;', 'if(burnout.live)tip.querySelector(".tip-row").style.display="none";const first=tip.hidden;')
        text = text.replace('render();\nif(window.demo.calendarOpen', 'render();\nburnout.ready();\nburnout.watch(next=>{const selected=pick?.id; if(project){const fresh=next.find(p=>p.id===project.id);if(!fresh){location.replace("02.html");return;}project.sessions=fresh.sessions;pick=project.sessions.find(s=>s.id===selected)||null;}projects.splice(0,projects.length,...next);render();});\nif(window.demo.calendarOpen')
        text = text.replace('render();previewTick(true);', 'render();previewTick(true);burnout.ready();')
        text = text.replace('if(window.demo.calendarOpen&&', 'if(!burnout.live&&window.demo.calendarOpen&&')
        text = text.replace('(()=>{const d=document.getElementById("project-approval-dialog")', '(()=>{const d=document.getElementById("project-approval-dialog")')
    text = text.replace('window.burnoutProjectApproval.show({id:"research-tutor",name:"research-tutor"})','if(!burnout.live)window.burnoutProjectApproval.show({id:"research-tutor",name:"research-tutor"})')
    (ui / 'screens' / f'{number}.html').write_text(text, encoding='utf-8')

# Package a separate desktop tree. The original tree remains the design preview.
desktop_ui = root / 'desktop' / 'ui-dist'
shutil.copytree(ui, desktop_ui, dirs_exist_ok=True)
supported = {'01', '02', '03', '06', '21', '22', '23', '24', '39', '40', '41'}
for screen in (desktop_ui / 'screens').glob('*.html'):
    if screen.stem not in supported:
        screen.unlink()
        continue
    text = screen.read_text(encoding='utf-8')
    # Desktop places theme in the title bar before the first paint.
    theme_start = text.find('<div class="sidebar-theme-wrap">')
    if theme_start >= 0:
        depth = 0
        for tag in re.finditer(r'<div\b[^>]*>|</div>', text[theme_start:]):
            depth += -1 if tag.group() == '</div>' else 1
            if depth == 0:
                theme_end = theme_start + tag.end()
                theme = text[theme_start:theme_end]
                text = text[:theme_start] + text[theme_end:]
                assert '<div class="burnout-theme"></div>' in text, f'missing theme slot: {screen}'
                text = text.replace('<div class="burnout-theme"></div>', '<div class="burnout-theme">' + theme + '</div>', 1)
                break
        else:
            raise ValueError(f'unclosed theme control: {screen}')
    text = text.replace('research-tutor', '')
    text = re.sub(r'(<span\b[^>]*id="(?:date-label|draft-label|month-title)"[^>]*>).*?(</span>)', r'\1\2', text)
    marker = 'window.demo='
    start = text.find(marker)
    if start >= 0:
        data_start = start + len(marker)
        data, length = json.JSONDecoder().raw_decode(text[data_start:])
        samples = []
        for project in data.get('projects', []):
            samples.extend([project.get('name', ''), project.get('path', '')])
            samples.extend(session.get('n', '') for session in project.get('sessions', []))
        data['projects'] = []
        app_start = text.find('(async function app()', data_start + length)
        script_end = text.find('</script>', data_start + length)
        assert script_end >= 0, f'missing fixture script end: {screen}'
        # Fixture setup and the live renderer share one script element.
        # Keep the renderer while discarding all fixture mutations before it.
        suffix = app_start if 0 <= app_start < script_end else script_end
        text = text[:data_start] + json.dumps(data) + ';' + text[suffix:]
        for sample in sorted(set(samples), key=len, reverse=True):
            if sample:
                text = text.replace('>' + sample + '<', '><')
        text = text.replace('<script>if(!burnout.live)window.burnoutProjectApproval.show({id:"research-tutor",name:"research-tutor"})</script>', '')
    if screen.stem == '02':
        rows = list(re.finditer(r'<a\b[^>]*class="project-row"[^>]*data-project="\d+"[^>]*>.*?</a>', text, re.DOTALL))
        if rows:
            template = rows[0].group()
            template = re.sub(r'(<span class="(?:primary|meta)">).*?(</span>)', r'\1\2', template)
            text = text[:rows[0].start()] + template + text[rows[0].end():]
            text = re.sub(r'<a\b[^>]*class="project-row"[^>]*data-project="(?:[1-9]\d*)"[^>]*>.*?</a>', '', text, flags=re.DOTALL)
        marker = '<div class="project-row sample-project"'
        while (sample_start := text.find(marker)) >= 0:
            depth = 0
            for tag in re.finditer(r'<div\b[^>]*>|</div>', text[sample_start:]):
                depth += -1 if tag.group() == '</div>' else 1
                if depth == 0:
                    text = text[:sample_start] + text[sample_start + tag.end():]
                    break
            else:
                raise ValueError('unclosed sample project row')
    screen.write_text(text, encoding='utf-8')
