"""U100. Prepare the offline row 200 walkthrough and two byte references."""
import argparse
from base64 import b64encode
import json
from pathlib import Path

import long_prescription as lens

ROOT = Path(__file__).resolve().parents[1]


def render(cli=None):
    original = lens.fixture(lens.INITIAL)
    edited = lens.fixture(lens.EDITED)
    _, canonical = lens.analyze(edited, lens.EDITED, cli)
    dense = json.loads((ROOT / 'examples/singlet.json').read_bytes())
    dense['analysis'].update(rings=1024, azimuths=1024)
    page = (ROOT / 'tools/desktop_check.html').read_text(encoding='utf-8')
    for marker, raw in (('@ORIGINAL@', original), ('@SAVED@', canonical),
                        ('@DENSE@', json.dumps(dense).encode('utf-8'))):
        if page.count(marker) != 1:
            raise ValueError(f'Expected one {marker} in the walkthrough')
        page = page.replace(marker, b64encode(raw).decode('ascii'))
    return page


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    args = parser.parse_args()
    output = ROOT / 'Desktop-check.html'
    view = render()
    if args.check:
        if output.read_text(encoding='utf-8') != view:
            raise SystemExit('Stale Desktop-check.html. Run make preview and commit the result.')
        print('Offline row 200 example and canonical edited copy verified.')
    else:
        output.write_text(view, encoding='utf-8')
