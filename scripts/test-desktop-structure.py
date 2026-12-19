from html.parser import HTMLParser
from pathlib import Path

class ProjectStructure(HTMLParser):
    def __init__(self):
        super().__init__()
        self.stack = []
        self.found = {}

    def handle_starttag(self, tag, attrs):
        attributes = dict(attrs)
        self.stack.append((tag, attributes))
        if attributes.get('id') in ('project-empty', 'no-monitored-projects'):
            self.found[attributes['id']] = any('project-list' in ancestor.get('class', '').split() for _, ancestor in self.stack)

    def handle_startendtag(self, tag, attrs):
        pass

    def handle_endtag(self, tag):
        for index in range(len(self.stack) - 1, -1, -1):
            if self.stack[index][0] == tag:
                self.stack = self.stack[:index]
                break

page = ProjectStructure()
page.feed(Path('desktop/ui-dist/screens/02.html').read_text(encoding='utf-8'))
assert page.found == {'no-monitored-projects': True, 'project-empty': True}, page.found
print('Desktop Projects list structure passed.')
