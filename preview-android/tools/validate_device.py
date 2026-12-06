"""Touch the real Rust UI on a connected device; inspect state, persistence and MCP.

The debug APK exposes its *current* hit rectangles in app-private storage. Every
operation below still goes through Android input and Recovery's touch machine.
No test-only navigation or business actions are called.
"""
import argparse
import atexit
import json
import io
import re
import secrets
import shlex
import subprocess
import sys
import time
import urllib.request
import urllib.error
import xml.etree.ElementTree as ET
import zipfile
from pathlib import Path
from PIL import Image

parser = argparse.ArgumentParser()
parser.add_argument('--adb', default='C:/Users/richkobe/.local/share/platform-tools/adb.exe')
target = parser.add_mutually_exclusive_group(required=True)
target.add_argument('--transport')
target.add_argument('--serial')
parser.add_argument('--section', choices=['all', 'wifi', 'mcp', 'feedback', 'connection', 'reset', 'menus', 'relabel'], default='all')
args = parser.parse_args()
package = 'com.richkobe.skywardpreview'
project = Path(__file__).resolve().parents[2]
gradle = (project / 'preview-android/app/build.gradle.kts').read_text('utf-8')
version = re.search(r'versionName\s*=\s*"([^"]+)"', gradle)[1]
version_code = re.search(r'versionCode\s*=\s*(\d+)', gradle)[1]
output = project / 'dist-release' / ('interactive-validation-' + version.split('-', 1)[1])
output.mkdir(parents=True, exist_ok=True)
checks = []
forward_port = None
run_start_epoch = None

def adb(*values, binary=False):
    target = ['-s', args.serial] if args.serial else ['-t', args.transport]
    result = subprocess.run([args.adb, *target, *map(str, values)], capture_output=True, timeout=35)
    result.check_returncode()
    return result.stdout if binary else result.stdout.decode('utf-8', 'replace')

def inspect():
    return json.loads(adb('exec-out', 'run-as', package, 'cat', 'files/preview-inspect.json'))

def wait(condition, seconds=20):
    deadline = time.monotonic() + seconds
    last = None
    while time.monotonic() < deadline:
        try:
            last = inspect()
            if condition(last):
                return last
        except (ValueError, subprocess.CalledProcessError):
            pass
        time.sleep(.18)
    raise AssertionError('Timed out; current screen=' + str(last and last.get('screen')))

def screen(name):
    return wait(lambda state: state['screen'] == name)

def read_download(path):
    return adb('exec-out', 'cat', path)

def exported_config_path(expected):
    directory = '/storage/emulated/0/Download/'
    for name in adb('shell', 'ls', '-1', directory).splitlines():
        if re.fullmatch(r'skyward-mcp(?: \(\d+\))?\.txt', name):
            path = directory + name
            if read_download(path) == expected:
                return path
    return None

def restart_app(dismiss_notice=False):
    before = inspect()['diagnostics']['sampledAtUptimeMs']
    adb('shell', 'am', 'force-stop', package)
    adb('shell', 'am', 'start', '-n', package + '/.RecoveryActivity')
    if dismiss_notice:
        dismiss_preview_notice()
    # The previous process's inspector file survives force-stop. Do not tap
    # old Home coordinates until the new process has produced its own frame.
    wait(lambda state: state['diagnostics']['sampledAtUptimeMs'] > before)
    screen('Home')

def swipe(x0, y0, x1, y1, duration=450):
    adb('shell', 'input', 'swipe', round(x0), round(y0), round(x1), round(y1), duration)
    time.sleep(.7)

def find(action, scroll=True):
    for attempt in range(13):
        state = inspect()
        # A fling can keep moving a just-found row after the swipe returns.
        # Read its resting coordinates rather than tapping an old frame.
        stable_since = None
        for _ in range(45):
            time.sleep(.12)
            current = inspect()
            if current['diagnostics']['sampledAtUptimeMs'] == state['diagnostics']['sampledAtUptimeMs']:
                continue
            if current['screen'] == state['screen'] and abs(current['scroll']-state['scroll']) < .5:
                if stable_since is None:
                    stable_since = time.monotonic()
                elif time.monotonic() - stable_since >= .5:
                    state = current
                    break
            else:
                stable_since = None
            state = current
        matching = [hit for hit in state['hits'] if hit['action'] == action]
        top = 0 if action in ['Back', 'Open(FileTools)', 'CaptureMenu'] else 150
        visible = [hit for hit in matching if hit['y'] >= top and hit['y'] + hit['h'] < state['height'] - (110 if state['navigationButtons'] else 30)]
        if visible:
            return visible[0]
        if not scroll:
            return matching[0] if matching else None
        if matching and matching[0]['y'] < 150:
            swipe(state['width']*.5, state['height']*.3, state['width']*.5, state['height']*.75)
        else:
            swipe(state['width']*.5, state['height']*.78, state['width']*.5, state['height']*.28)
    raise AssertionError('Could not find visible action ' + action)

def tap(action, accept=True):
    hit = find(action)
    adb('shell', 'input', 'tap', round(hit['x'] + hit['w']/2), round(hit['y'] + hit['h']/2))
    time.sleep(.65)
    if accept and action != "ConfirmDestructive" and any(h["action"] == "ConfirmDestructive" for h in inspect()["hits"]):
        tap("ConfirmDestructive", accept=False)

def window_xml():
    path = '/data/local/tmp/skyward-preview-window.xml'
    result = adb('shell', 'uiautomator', 'dump', '--compressed', path)
    if 'dumped to' not in result:
        return ''
    return adb('exec-out', 'cat', path)

def native_item(label):
    raw = window_xml()
    xml = raw[raw.index("<?xml"):raw.rfind("</hierarchy>") + len("</hierarchy>")]
    node = next((n for n in ET.fromstring(xml).iter("node") if n.get("text") == label), None)
    assert node is not None, "Missing native dialog item: " + label
    left, top, right, bottom = map(int, re.findall(r"\d+", node.get("bounds")))
    adb("shell", "input", "tap", (left+right)//2, (top+bottom)//2)
    time.sleep(.8)

def back():
    adb('shell', 'input', 'keyevent', 4)
    time.sleep(.7)

def return_from_native_activity():
    before = inspect()['diagnostics']['sampledAtUptimeMs']
    back()
    # The Rust page can still publish its last frame while Android's chooser
    # is finishing. Wait for the actual window and resumed renderer, without
    # retrying the next tap or executing actions through the inspector.
    raw = window_xml()
    assert 'Skyward Recovery 原生交互界面' in raw, 'Native activity did not return to Recovery'
    focus = adb('shell', 'dumpsys', 'window')
    assert re.search(r'mCurrentFocus=.*com\.richkobe\.skywardpreview/(?:com\.richkobe\.skywardpreview)?\.RecoveryActivity', focus), 'Recovery window has not regained focus'
    wait(lambda state: state['diagnostics']['sampledAtUptimeMs'] > before)

def check(label, condition=True):
    assert condition, label
    checks.append(label)
    print('PASS:', label, flush=True)
    (output / ('progress-' + args.section + '.json')).write_text(json.dumps({'checks': checks, 'count': len(checks), 'section': args.section}, ensure_ascii=False, indent=2), encoding='utf-8')

def capture(name):
    (output / (name + '.png')).write_bytes(adb('exec-out', 'screencap', '-p', binary=True))

def confirm(action, complete=True):
    hit = find(action)
    start = hit['x'] + hit['h']/2
    end = hit['x'] + hit['w'] - hit['h']/2
    swipe(start, hit['y'] + hit['h']/2, end if complete else start + 20, hit['y'] + hit['h']/2, 500)
    if complete and any(h["action"] == "ConfirmDestructive" for h in inspect()["hits"]):
        tap("ConfirmDestructive", accept=False)

def dismiss_preview_notice():
    for attempt in range(4):
        raw = window_xml()
        if '<?xml' not in raw:
            continue
        raw = raw[raw.index('<?xml'):raw.rfind('</hierarchy>') + len('</hierarchy>')]
        nodes = list(ET.fromstring(raw).iter('node'))
        if any(n.get('resource-id') == 'android:id/aerr_wait' for n in nodes):
            raise AssertionError('Android reports an unresponsive window during startup')
        fullscreen_ok = next((n for n in nodes if n.get('text') in ['Got it', '知道了', '我知道了'] and n.get('package') in ['android', 'com.android.systemui']), None)
        button = fullscreen_ok if fullscreen_ok is not None else next((n for n in nodes if n.get('text') == '明白，开始预览'), None)
        if button is None:
            if attempt == 0:
                time.sleep(1)
                continue
            return False
        left, top, right, bottom = map(int, re.findall(r'\d+', button.get('bounds')))
        accepting_preview = button.get('text') == '明白，开始预览'
        if accepting_preview:
            capture('first-launch-notice')
            checkbox = next((n for n in nodes if n.get('text') == '不再提示'), None)
            check('preview notice offers unchecked suppression checkbox', checkbox is not None and checkbox.get('checked') == 'false')
            x0,y0,x1,y1 = map(int,re.findall(r'\d+',checkbox.get('bounds')))
            adb('shell','input','tap',(x0+x1)//2,(y0+y1)//2)
        adb('shell', 'input', 'tap', (left+right)//2, (top+bottom)//2)
        time.sleep(1)
        if accepting_preview:
            check('first launch explains preview and real MCP boundary')
            return True
        print('Android system overlay dismissed; retrying the app notice', flush=True)
    raise AssertionError('Android system dialog prevents interaction')

def validate_notice_recreation():
    # Change only this isolated AVD's configuration. An unacknowledged safety
    # notice must survive Activity recreation; restore the emulator's mode.
    original = adb('shell', 'cmd', 'uimode', 'night').strip().split()[-1]
    assert original in ('yes', 'no', 'auto'), original
    def notice_visible():
        deadline = time.monotonic() + 40
        while time.monotonic() < deadline:
            raw = window_xml()
            if 'android:id/aerr_wait' in raw:
                raise AssertionError('Android system ANR obstructs startup regression')
            if '明白，开始预览' in raw and '不再提示' in raw:
                return
            time.sleep(.3)
        raise AssertionError('Unacknowledged preview notice disappeared during Activity recreation')
    notice_visible()
    before = inspect()['activityCreatedAtUptimeMs']
    try:
        adb('shell', 'cmd', 'uimode', 'night', 'no' if original == 'yes' else 'yes')
        wait(lambda state: state.get('activityCreatedAtUptimeMs') not in (None, before), seconds=60)
        notice_visible()
        capture('first-launch-after-recreation')
        check('unacknowledged preview notice survives Android Activity recreation')
    finally:
        before_restore = inspect()['activityCreatedAtUptimeMs']
        adb('shell', 'cmd', 'uimode', 'night', original)
        wait(lambda state: state.get('activityCreatedAtUptimeMs') not in (None, before_restore), seconds=60)
    notice_visible()

def cleanup():
    if forward_port:
        try:
            adb('forward', '--remove', 'tcp:' + str(forward_port))
        except Exception:
            pass
    try:
        adb('shell', 'am', 'stopservice', '-n', package + '/.McpService')
    except Exception:
        pass

atexit.register(cleanup)

def save_failed_run(kind, value, traceback):
    # Preserve the untouched failing screen before process cleanup or AVD stop.
    try:
        capture('failure-' + args.section)
        (output / ('failure-' + args.section + '.json')).write_text(
            json.dumps(inspect(), ensure_ascii=False, indent=2), encoding='utf8')
    except Exception:
        pass
    sys.__excepthook__(kind, value, traceback)

sys.excepthook = save_failed_run

def prepare():
    global run_start_epoch
    run_start_epoch = float(adb('shell', 'date', '+%s.%N').strip())
    metadata = adb('shell', 'dumpsys', 'package', package)
    check(f'installed APK is {version} ({version_code})', f'versionCode={version_code} ' in metadata and f'versionName={version}' in metadata)

    try:
        previous = inspect()
        previous_sample = previous['diagnostics']['sampledAtUptimeMs']
        previous_activity = previous.get('activityCreatedAtUptimeMs')
    except (ValueError, KeyError, subprocess.CalledProcessError):
        previous_sample = -1
        previous_activity = None
    adb('shell','am','force-stop',package)
    adb('shell', 'am', 'start', '-n', package + '/.RecoveryActivity')
    # Uptime restarts at zero after an AVD reboot. Comparing with the old
    # process's saved uptime can otherwise stall against a perfectly live UI.
    wait(lambda state: state.get('activityCreatedAtUptimeMs') not in (None, previous_activity)
         and state['diagnostics']['sampledAtUptimeMs'] >= state['activityCreatedAtUptimeMs'], seconds=120)
    if previous_sample < 0 and args.serial == 'emulator-5576':
        validate_notice_recreation()
    accepted_notice = dismiss_preview_notice()
    if previous_sample < 0:
        assert accepted_notice, 'Fresh install did not show the preview notice'
    wait(lambda state: state.get('activityCreatedAtUptimeMs') not in (None, previous_activity)
         and state['diagnostics']['sampledAtUptimeMs'] >= state['activityCreatedAtUptimeMs'])
    state = wait(lambda state: bool(state.get('hits')))
    for attempt in range(12):
        if state['screen'] == 'Home':
            break
        if any(hit['action'] == 'Dismiss' for hit in state['hits']):
            tap('Dismiss')
        else:
            back()
        state = inspect()
    else:
        raise AssertionError('Could not return to Home from ' + state['screen'])
    focused = adb('shell', 'dumpsys', 'window')
    check('native window is unobstructed', any('mCurrentFocus=' in line and package + '/' in line and 'RecoveryActivity' in line for line in focused.splitlines()))
    capture('native-home')
    check('native UI remains visible', inspect()['diagnostics']['ui']['displayOn'])
    time.sleep(2)
    check('native UI does not disappear after initial frame', inspect()['diagnostics']['ui']['displayOn'])


def validate_keypad_and_shade():
    # Decrypt using the actual Recovery keypad, including a rejected attempt.
    tap('Open(Decrypt)')
    screen('Decrypt')
    if inspect()['data'].startswith('Locked'):
        # These names are the real Debug names of the keypad's Cap values.
        for digit in '0000':
            tap("Type(Char('" + digit + "'))")
        tap('Type(Enter)')
        check('wrong PIN remains locked', inspect()['data'].startswith('Locked'))
        if inspect().get('popup'):
            tap('ClosePopup')
        # A failed attempt clears the input in Recovery. The keypad is reused.
        for digit in '1234':
            tap("Type(Char('" + digit + "'))")
        tap('Type(Enter)')
        wait(lambda state: state['data'] == 'Open')
        check('PIN entry decrypts fixture state')
    back()
    screen('Home')

    validate_control_centre()

def validate_control_centre():
    # Keep the control centre open long enough to detect a flash-and-dismiss bug.
    state = inspect()
    # Start within Recovery's status bar rather than Android's reserved
    # physical-edge gesture strip in the immersive preview activity.
    swipe(state['width']*.5, 60, state['width']*.5, state['height']*.6, 650)
    wait(lambda s: s['diagnostics']['ui']['controlCentre'])
    time.sleep(1.2)
    check('control centre stays open after release', inspect()['diagnostics']['ui']['controlCentre'])
    capture('native-control-centre')
    adb('shell','input','tap',round(state['width']*.5),round(state['height']*.92))
    wait(lambda s: not s['diagnostics']['ui']['controlCentre'])


def validate_wifi():
    def restart():
        restart_app()

    def join_fixture():
        tap('Open(Wlan)')
        screen('Wlan')
        tap('JoinNetwork(0)')
        screen('WlanPassword')
        for letter in 'skywardx':
            tap("Type(Char('" + letter + "'))")
        tap('Type(Enter)')
        screen('Wlan')
        wait(lambda s: s['diagnostics']['wlan']['savedCount'] == 1)

    tap('Open(Settings)')
    if not inspect()['diagnostics']['wlan']['remember']:
        tap('Toggle(RememberWlan)')
    if not inspect()['diagnostics']['wlan']['autoConnect']:
        tap('Toggle(AutoWlan)')
    tap('ForgetWlan')
    tap('ConfirmForgetWlan')
    restart()
    join_fixture()
    check('successful Wi-Fi connection saves fixture password')
    restart()
    check('saved Wi-Fi reconnects after app restart', inspect()['diagnostics']['wlan']['joined'] is not None)
    tap('Open(Settings)')
    tap('Toggle(AutoWlan)')
    check('disabling auto-connect preserves saved credentials', inspect()['diagnostics']['wlan']['savedCount'] == 1)
    restart()
    wlan = inspect()['diagnostics']['wlan']
    check('disabled auto-connect survives restart without reconnecting', not wlan['autoConnect'] and wlan['savedCount'] == 1 and wlan['joined'] is None)
    tap('Open(Settings)')
    tap('Toggle(AutoWlan)')
    restart()
    check('re-enabling auto-connect reconnects saved network', inspect()['diagnostics']['wlan']['joined'] is not None)
    tap('Open(Wlan)')
    tap('OpenJoined')
    screen('WlanNetwork')
    tap('LeaveNetwork')
    check('forget network asks for confirmation', inspect()['popup'] is not None)
    tap('ClosePopup')
    check('cancel keeps the connected network', inspect()['diagnostics']['wlan']['savedCount'] == 1)
    tap('LeaveNetwork'); tap('ConfirmLeaveNetwork')
    wait(lambda s: s['diagnostics']['wlan']['savedCount'] == 0 and s['diagnostics']['wlan']['joined'] is None)
    restart()
    check('forgetting one network prevents reconnection after restart', inspect()['diagnostics']['wlan']['savedCount'] == 0 and inspect()['diagnostics']['wlan']['joined'] is None)
    join_fixture()
    back(); tap('Open(Settings)'); tap('ForgetWlan')
    check('clear Wi-Fi asks for confirmation', inspect()['popup'] is not None)
    tap('ClosePopup')
    check('cancel clear keeps saved password', inspect()['diagnostics']['wlan']['savedCount'] == 1)
    tap('ForgetWlan'); tap('ConfirmForgetWlan')
    check('clear saved Wi-Fi removes all credentials', inspect()['diagnostics']['wlan']['savedCount'] == 0)
    restart()
    check('cleared Wi-Fi does not reconnect after restart', inspect()['diagnostics']['wlan']['savedCount'] == 0 and inspect()['diagnostics']['wlan']['joined'] is None)
    join_fixture()
    back(); tap('Open(Settings)'); tap('Toggle(RememberWlan)')
    tap('ConfirmDisableRememberWlan')
    check('disabling password saving clears saved credentials', inspect()['diagnostics']['wlan']['savedCount'] == 0)
    restart()
    wlan = inspect()['diagnostics']['wlan']
    check('disabled password saving and cleared records survive restart', not wlan['remember'] and wlan['savedCount'] == 0 and wlan['joined'] is None)
    tap('Open(Settings)'); tap('Toggle(RememberWlan)'); back()
    screen('Home')


def validate_interface():
    state = inspect()
    tap('Open(About)')
    screen('About')
    capture('native-about-avatar')
    back()

    tap('Open(Advanced)')
    tap('Open(Files)')
    screen('Files')
    tap('Open(FileTools)')
    check('manager menu is a popup', inspect()['screen'] == 'Files' and inspect()['diagnostics']['ui']['fileMenu'] == 'FileTools')
    capture('native-file-popup')
    tap('Open(FileSort)')
    check('sort menu stays over manager', inspect()['screen'] == 'Files')
    tap('SetFileSort(Size)')
    check('manager sorting applies and closes popup', inspect()['diagnostics']['files']['sort'] == 'Size' and inspect()['diagnostics']['ui']['fileMenu'] is None)
    tap('Open(FileTools)'); tap('Open(FileRoot)'); tap('SetFileRoot(System)')
    check('manager switches to system root', inspect()['diagnostics']['files']['path'] == '/')
    back(); back(); screen('Home')
    tap('Open(Install)'); tap('Open(Choose(Storage))'); screen('Choose(Storage)')
    tap('Open(FileTools)')
    check('installer has same popup tools', inspect()['screen'] == 'Choose(Storage)' and len(inspect()['hits']) >= 4)
    tap('Open(FileSort)'); tap('SetFileSort(Name)')
    check('installer sorting applies in place', inspect()['screen'] == 'Choose(Storage)' and inspect()['diagnostics']['files']['sort'] == 'Name')
    back(); back(); screen('Home')

    tap('Open(Modules)')
    screen('Modules')
    before = json.loads(inspect()['modules'])[0]['disabled']
    tap('ModuleServed(0)')
    wait(lambda state: json.loads(state['modules'])[0]['disabled'] != before)
    check('module switch updates saved state')
    tap('ModuleRemoved(0)')
    check('module removal flag changes', json.loads(inspect()['modules'])[0]['removing'])
    tap('ModuleRemoved(0)')
    capture('native-modules')
    back()
    tap('Open(Settings)')
    screen('Settings')
    tap('Theme { dark: true }')
    check('dark theme applies', inspect()['dark'])
    capture('native-settings-dark')
    tap('Theme { dark: false }')
    hit = find('Slider(Brightness)')
    old_brightness = inspect()['brightness']
    swipe(hit['x'] + hit['w']*.25, hit['y'] + hit['h']/2, hit['x'] + hit['w']*.8, hit['y'] + hit['h']/2)
    check('brightness slider changes value', inspect()['brightness'] > .65)
    hit = find('Slider(Brightness)')
    swipe(hit['x'] + hit['w']*.8, hit['y'] + hit['h']/2, hit['x'] + hit['w']*old_brightness, hit['y'] + hit['h']/2)

    def saved_media():
        query = 'content query --uri content://media/external/images/media --projection _id:_display_name:mime_type --where "relative_path=\'Pictures/Skyward/\'"'
        raw = adb('shell', query)
        return {int(identifier): (name, mime) for identifier, name, mime in re.findall(r'_id=(\d+), _display_name=([^,\r\n]+), mime_type=([^\r\n]+)', raw)}

    def await_media(previous, mime):
        deadline = time.monotonic() + 25
        while time.monotonic() < deadline:
            added = [(identifier, name) for identifier, (name, kind) in saved_media().items() if identifier not in previous and kind.strip() == mime]
            if added:
                identifier, name = added[-1]
                raw = adb('exec-out', 'content', 'read', '--uri', 'content://media/external/images/media/' + str(identifier), binary=True)
                (output / name).write_bytes(raw)
                return Image.open(io.BytesIO(raw))
            time.sleep(.5)
        raise AssertionError('No saved ' + mime + ' capture in MediaStore')

    if not inspect()['ball']:
        tap('Toggle(ScreenshotBall)')
    previous = saved_media()
    ball = find('CaptureMenu', scroll=False)
    tap('CaptureMenu'); tap('CaptureScreenshot')
    image = await_media(previous, 'image/png')
    check('PNG saves and decodes at full render size', image.format == 'PNG' and image.size == (state['width'], state['height']))
    check('PNG excludes the floating capture control', image.convert('RGB').getpixel((round(ball['x'] + ball['w']/2), round(ball['y'] + ball['h']/2))) != (20,103,224))
    previous = saved_media()
    tap('CaptureMenu'); tap('CaptureGif')
    wait(lambda s: s['gifRecording'])
    time.sleep(2.0)
    tap('CaptureMenu'); tap('CaptureGif')
    wait(lambda s: not s['gifRecording'])
    image = await_media(previous, 'image/gif')
    check('GIF saves multiple decodable frames', image.format == 'GIF' and getattr(image, 'n_frames', 1) >= 2 and image.width <= 720)
    tap('Toggle(ScreenshotBall)')

    tap('Open(Navigation)')
    screen('Navigation')
    tap('NavigationMode(false)')
    state = inspect()
    check('gesture mode hides virtual buttons', not state['navigationButtons'])
    swipe(3, state['height']*.55, 45, state['height']*.55, 300)
    check('short edge swipe cancels', inspect()['screen'] == 'Navigation')
    swipe(3, state['height']*.55, state['width']*.55, state['height']*.55)
    screen('Settings')
    check('left edge swipe goes back')
    tap('Open(Navigation)')
    state = inspect()
    swipe(state['width']-3, state['height']*.55, state['width']*.45, state['height']*.55)
    screen('Settings')
    check('right edge swipe goes back')
    tap('Open(Navigation)')
    tap('NavigationMode(true)')
    tap('Open(VirtualNavigation)')
    tap('BackOrder(true)')
    check('right-hand Back layout applies', inspect()['backRight'])
    state = inspect()
    swipe(3, state['height']*.5, state['width']*.55, state['height']*.5)
    check('edge swipe is inert in virtual-button mode', inspect()['screen'] == 'VirtualNavigation')
    back()
    tap('NavigationMode(false)')
    back()

    back()
    screen('Home')
    tap('Open(Install)')
    tap('Sideload')
    screen('Installing')
    back()
    screen('Install')
    check('cancelling preview installation clears pending installer', inspect()['install'] == 'Idle')
    back()
    tap('Open(Wipe)')
    tap('WipeItem(Logs)')
    confirm('Confirm(Wipe)', complete=False)
    check('short confirmation swipe cancels', inspect()['screen'] == 'Wipe')
    confirm('Confirm(Wipe)')
    screen('Erase')
    wait(lambda state: 'outcome: Some(Ok' in state['erase'])
    check('confirmation swipe runs fixture wipe to completion')
    tap('Dismiss')
    screen('Home')


def validate_mcp():
    global forward_port
    expected_disabled = json.loads(inspect()['modules'])[0]['disabled']
    tap('Open(Settings)')
    tap('Open(Mcp)')
    screen('Mcp')
    check('temporary USB pre-copy action is absent', not any(h['action'] == 'CopyMcpUsbConfiguration' for h in inspect()['hits']))
    if inspect()['mcpEnabled']:
        tap('Toggle(Mcp)')
        wait(lambda state:not state['mcpEnabled'])
    tap('Toggle(Mcp)')
    wait(lambda state: state['mcpEnabled'] and state['mcpAddress'])
    tap('CopyMcpConfiguration')
    state = wait(lambda state: 'mcpServers' in state['clipboard'] and state['systemClipboardVerified'])
    config = json.loads(state['clipboard'])
    check('Android system clipboard contains copied configuration', state['systemClipboardVerified'])
    key = config['mcpServers']['skyward']['headers']['Authorization']
    adb('shell', 'input', 'keyevent', 4)  # close Android copy/share sheet
    time.sleep(.4)
    forward_port = int(adb('forward', 'tcp:0', 'tcp:47655').strip())

    def http(method, path, value=None, auth=True, headers=None):
        data = None if value is None else json.dumps(value).encode()
        # The forwarded transport has a random desktop port; the HTTP service's
        # authority remains the device listener, which deliberately validates Host.
        fields = {'Content-Type': 'application/json', 'Host': '127.0.0.1:47655'}
        if auth:
            fields['Authorization'] = key
        if headers:
            fields.update(headers)
        request = urllib.request.Request('http://127.0.0.1:' + str(forward_port) + path, data=data, headers=fields, method=method)
        try:
            with urllib.request.urlopen(request, timeout=5) as response:
                return response.status, response.read()
        except urllib.error.HTTPError as error:
            return error.code, error.read()

    check('MCP rejects missing key', http('POST', '/mcp', {}, auth=False)[0] == 401)
    check('MCP rejects foreign Origin', http('POST', '/mcp', {}, headers={'Origin':'https://example.org'})[0] == 403)
    for version in ['2025-11-25','2025-06-18','2025-03-26']:
        code, raw = http('POST','/mcp',{'jsonrpc':'2.0','id':1,'method':'initialize','params':{'protocolVersion':version}})
        check('MCP initialize ' + version, code == 200 and json.loads(raw)['result']['protocolVersion'] == version)
    code, raw = http('POST','/mcp',{'jsonrpc':'2.0','id':2,'method':'tools/list'})
    tools = json.loads(raw)['result']['tools']
    check('MCP lists 18 query-only tools', code == 200 and len(tools) == 18 and all(tool['annotations']['readOnlyHint'] for tool in tools))
    for forbidden in ['wipe','mount','execute_shell','get_mount_status','get_wipe_status','get_terminal_status']:
        code,raw=http('POST','/mcp',{'jsonrpc':'2.0','id':9,'method':'tools/call','params':{'name':forbidden,'arguments':{}}})
        check('MCP rejects unavailable operation '+forbidden,'error' in json.loads(raw))
    for tool in tools:
        code, raw = http('POST','/mcp',{'jsonrpc':'2.0','id':3,'method':'tools/call','params':{'name':tool['name'],'arguments':{}}})
        result = json.loads(raw)['result']
        check('MCP tool ' + tool['name'], code == 200 and result['content'][0]['text'])
        if tool['name'] not in ['get_build_info','get_device_info','get_boot_status','list_partitions','get_update_status']:
            payload = json.loads(result['content'][0]['text'])
            assert payload.get('available') and payload.get('source') == 'Android preview sandbox' and payload.get('value') is not None, tool['name']
            if tool['name'] == 'get_feature_inventory':
                check('MCP inventory covers every page', len(payload['value']['checkpoints']) >= 55)
                check('inventory distinguishes destructive operations from queries', all(p['remoteExecution'] is False and 'readOnly' not in p for p in payload['value']['checkpoints']) and any(p['operationRisk']=='destructive' for p in payload['value']['checkpoints']))
    check('config download requires key', http('GET','/config',auth=False)[0] == 401)
    code, raw = http('GET','/config')
    check('config downloads usable JSON', code == 200 and json.loads(raw)['mcpServers']['skyward']['headers']['Authorization'] == key)
    check('computer connection page served', b'copy-config' in http('GET','/connect',auth=False)[1])
    # A service key is visible on this screen. Do not save it in the screenshots.

    restart_app()
    check('module state survives app restart', json.loads(inspect()['modules'])[0]['disabled'] == expected_disabled)
    tap('Open(Settings)')
    tap('Open(Mcp)')
    tap('Toggle(Mcp)')
    wait(lambda state: state['mcpEnabled'])
    tap('CopyMcpConfiguration')
    new = json.loads(wait(lambda state: 'mcpServers' in state['clipboard'])['clipboard'])
    check('new MCP session rotates key', new['mcpServers']['skyward']['headers']['Authorization'] != key)
    adb('shell','input','keyevent',4)
    tap('Toggle(Mcp)')
    wait(lambda state: not state['mcpEnabled'])
    adb('forward','--remove','tcp:' + str(forward_port))
    forward_port = None
    check('MCP stops when disabled')
    back();screen('Settings');back();screen('Home')
    check('UI remains interactive after clipboard dialog and MCP restart')


def validate_feedback():
    def word(value):
        for letter in value:
            tap("Type(Char('" + letter + "'))")

    def home():
        for _ in range(12):
            if inspect()['screen'] == 'Home':
                return
            back()
        raise AssertionError('Unable to return Home')

    def hold(action):
        hit = find(action)
        x,y = hit['x']+hit['w']/2, hit['y']+hit['h']/2
        swipe(x,y,x,y,750)

    # Fresh defaults are checked on this task's isolated emulator only.
    state = inspect()
    if args.serial == 'emulator-5576' and not state['security']['configured']:
        check('default brightness is ten percent', abs(state['brightness'] - .10) < .001)
        check('screenshot floating ball is enabled by default', state['ball'])
        for duration, dx, dy in [(80, -.18, .08), (25, .12, -.06), (1, -.10, .06)]:
            ball = find('CaptureMenu', scroll=False)
            x, y = ball['x'] + ball['w']/2, ball['y'] + ball['h']/2
            swipe(x, y, x + state['width']*dx, y + state['height']*dy, duration)
            after = inspect()
            check(f'fast {duration}ms drag moves without a click',
                  not after['captureMenu'] and abs(after['ballX']-state['ballX']) > .03)
            state = after
        tap('CaptureMenu')
        check('short tap still opens capture menu', inspect()['captureMenu'])
        adb('shell', 'input', 'tap', round(state['width']*.12), round(state['height']*.35))
        wait(lambda s:not s['captureMenu'])
        ball = find('CaptureMenu', scroll=False)
        swipe(ball['x']+ball['w']/2, ball['y']+ball['h']/2, state['width']*.5, state['height']*.98, 80)
        check('quick drag to removal zone disables ball', not inspect()['ball'])

    state=inspect()
    actual=int(adb('shell','date','+%s').strip())
    check('wall clock uses current Android epoch',abs(state['host']['unixSeconds']-actual)<4)
    battery=adb('shell','dumpsys','battery')
    level=int(re.search(r'level:\s*(\d+)',battery).group(1))
    scale=int(re.search(r'scale:\s*(\d+)',battery).group(1))
    check('battery level matches Android service',state['host']['batteryLevel']==round(level*100/scale))
    tap('Open(Settings)');tap('Open(About)');screen('About')
    support=find('Open(Appreciation)', scroll=False)
    check('about contact and appreciation fit the first screen', support is not None and abs(inspect()['scroll']) < .5 and support['y']+support['h'] < inspect()['height']-110)
    check('appreciation button appears below avatar',support['y']>=support['h']*415/48)
    capture('native-about-support')
    tap('Open(Appreciation)');screen('Appreciation')
    capture('native-appreciation')
    check('appreciation opens supplied code in original UI')
    back();screen('About');home()
    tap('Open(Advanced)');tap('Open(Files)')
    if inspect()['diagnostics']['files']['path'].rstrip('/') != '/storage/emulated/0':
        tap('Open(FileTools)');tap('Open(FileRoot)');tap('SetFileRoot(User)')
    before=inspect()['diagnostics']['files']['favoriteCount']
    tap('Open(FileTools)')
    if before == 0:
        tap('ToggleFavorite')
    tap('Open(FileFavorites)')
    screen('FileFavorites')
    check('favourites open in dedicated original-UI page',inspect()['diagnostics']['files']['favoriteCount']>=1)
    capture('native-favourites')
    tap('OpenFavorite(0)'); screen('Files')
    check('favourite opens saved folder and closes favourites page')
    home()
    # feedback is also run on its own after clearing the emulator fixture.
    # Internal-storage picking is unavailable until the sample data is open.
    if inspect()['data'].startswith('Locked'):
        tap('Open(Decrypt)');screen('Decrypt');word('1234');tap('Type(Enter)')
        wait(lambda s:s['data']=='Open');home()
    tap('Open(Install)');tap('Open(Choose(Storage))')
    tap('Open(FileTools)');tap('Open(FileFavorites)');screen('FileFavorites')
    tap('OpenFavorite(0)');screen('Choose(Storage)')
    check('installer favourites preserve file-picker context')
    home();tap('Open(Settings)');tap('Open(OperationSecurity)');screen('OperationSecurity')
    tap('SetOperationPassword');screen('OperationPassword')
    word('001234')
    check('six-digit PIN keeps leading zeroes', inspect()['security']['inputLength']==6)
    word('7')
    check('seventh digit is rejected', inspect()['security']['inputLength']==6)
    tap('ToggleOperationPasswordVisibility')
    check('eye shows current input', inspect()['security']['inputVisible'])
    capture('native-six-digit-pin-visible')
    tap('Type(Enter)')
    check('new operation password requires repeat',inspect()['security']['flow']=='Repeat')
    check('repeat step masks input again', not inspect()['security']['inputVisible'])
    word('998877');tap('Type(Enter)')
    check('mismatched repeat does not configure a lock',not inspect()['security']['configured'])
    word('001234');tap('Type(Enter)')
    wait(lambda s:s['security']['configured'])
    screen('OperationSecurity')
    check('independent password is configured')
    capture('native-operation-security')
    home();tap('Open(Modules)')
    before=json.loads(inspect()['modules'])[0]['disabled']
    tap('ModuleServed(0)', accept=False)
    check('module change requires confirmation before password', inspect()['popup'] is not None and inspect()['screen']=='Modules')
    tap('ClosePopup')
    check('cancel leaves module unchanged',json.loads(inspect()['modules'])[0]['disabled']==before)
    tap('ModuleServed(0)');screen('OperationPassword')
    capture('native-operation-password')
    word('998877');tap('Type(Enter)')
    check('wrong password cannot toggle a module',json.loads(inspect()['modules'])[0]['disabled']==before and inspect()['screen']=='OperationPassword')
    back();screen('Modules')
    check('cancel password leaves module unchanged',json.loads(inspect()['modules'])[0]['disabled']==before)
    tap('ModuleServed(0)');word('001234');tap('Type(Enter)')
    wait(lambda s:json.loads(s['modules'])[0]['disabled']!=before)
    check('correct password authorizes the exact module operation')
    tap('ModuleServed(0)');screen('OperationPassword')
    check('next operation asks for password again')
    back();home()
    restart_app()
    check('password and suppression preference survive restart',inspect()['security']['configured'])
    tap('Open(Settings)');screen('Settings');tap('Open(OperationSecurity)');screen('OperationSecurity');tap('SetOperationPassword')
    word('001234');tap('Type(Enter)')
    wait(lambda s:s['security']['flow']=='New')
    check('password change verifies current credential first')
    word('654321');tap('Type(Enter)');word('654321');tap('Type(Enter)')
    screen('OperationSecurity')
    tap('DisableOperationPassword', accept=False)
    check('clearing operation password requires explicit confirmation', inspect()['popup'] is not None and inspect()['security']['configured'])
    capture('native-clear-password-confirmation')
    tap('ClosePopup')
    check('cancel does not clear the operation password', inspect()['security']['configured'] and inspect()['screen']=='OperationSecurity')
    tap('DisableOperationPassword', accept=False);back()
    check('back dismisses confirmation without clearing password', inspect()['security']['configured'])
    tap('DisableOperationPassword');word('654321');tap('Type(Enter)')
    wait(lambda s:not s['security']['configured'])
    check('changed password can disable confirmation')
    home()
    if inspect()['data'].startswith('Locked'):
        tap('Open(Decrypt)');screen('Decrypt');word('1234');tap('Type(Enter)')
        wait(lambda s:s['data']=='Open');home()
    tap('Open(Modules)');screen('Modules')
    if json.loads(inspect()['modules'])[0]['disabled']!=before:
        tap('ModuleServed(0)')
        wait(lambda s:json.loads(s['modules'])[0]['disabled']==before)
    check('module fixture is restored after password checks')
    home();tap('Open(Restore)')
    screen('Restore')
    if inspect()['diagnostics']['restore']['backupCount'] == 0:
        # A clean install has no backup. Create it through the actual UI;
        # never depend on a backup left behind by an earlier test run.
        home();tap('Open(Backup)');screen('Backup')
        confirm('Confirm(Backup)')
        wait(lambda s:'Saved(' in s['backup'] and s['work'] is None)
        check('backup fixture is created through the preview UI')
        home();tap('Open(Restore)');screen('Restore')
    hold('OpenBackup(0)')
    check('backup long press opens a menu without opening backup',inspect()['popup'] is not None and inspect()['screen']=='Restore')
    capture('native-backup-menu')
    tap('AskDeleteBackup(0)')
    check('backup deletion asks for confirmation',inspect()['popup'] is not None)
    tap('ClosePopup')
    check('cancel keeps backup available',any(h['action']=='OpenBackup(0)' for h in inspect()['hits']))
    hold('OpenBackup(0)');tap('ShareBackup(0)')
    time.sleep(1)
    cached=adb('exec-out','run-as',package,'ls','cache/shared-backups')
    check('backup share creates a real preview ZIP', '.zip' in cached)
    adb('shell','input','keyevent',4)
    home()


def validate_connection():
    edited_key=''.join(secrets.choice('abcdefghijklmnopqrstuvwxyz') for _ in range(3))
    def type_text(text):
        for c in text:
            action="Type(Char('"+c+"'))"
            if not any(h['action']==action for h in inspect()['hits']):
                tap('Type(Show(Digits))' if c in '0123456789-/:;()$&@\".,?!' else 'Type(Show(Letters))')
            tap(action)

    def hold(action):
        hit=find(action);x,y=hit['x']+hit['w']/2,hit['y']+hit['h']/2
        swipe(x,y,x,y,750)

    tap('Open(Settings)');tap('Open(Mcp)');tap('Toggle(Mcp)')
    wait(lambda s:s['mcpEnabled'] and s['mcpAddress'] is not None)
    original=inspect()['mcpAddress']
    hold('CopyMcp(false)');screen('McpEdit')
    capture('native-mcp-edit-address')
    check('long press opens address editor')
    for _ in range(4):tap('Type(Backspace)')
    type_text('/x');tap('Type(Enter)')
    wait(lambda s:s['mcpEnabled'] and s['mcpAddress']==original)
    check('invalid endpoint does not replace working listener',inspect()['screen'] in ('McpEdit','Mcp'))
    if inspect().get('popup'):
        tap('ClosePopup')
    if inspect()['screen']=='McpEdit':
        back()
    screen('Mcp')
    hold('CopyMcp(false)');screen('McpEdit')
    for _ in range(9):tap('Type(Backspace)')
    type_text('47656/mcp');tap('Type(Enter)')
    wait(lambda s:s['mcpAddress'] is not None and ':47656/mcp' in s['mcpAddress'])
    screen('Mcp')
    check('edited port changes actual advertised listener')
    tap('CopyMcpConfiguration');old_auth=json.loads(inspect()['clipboard'])['mcpServers']['skyward']['headers']['Authorization'];back()
    hold('CopyMcp(true)');screen('McpEdit');tap('ClearMcpEdit');type_text('x');back();screen('Mcp')
    tap('CopyMcpConfiguration');check('Back discards the unsaved key',json.loads(inspect()['clipboard'])['mcpServers']['skyward']['headers']['Authorization']==old_auth);back()
    hold('CopyMcp(true)');screen('McpEdit');tap('ClearMcpEdit');type_text(edited_key);tap('Type(Enter)')
    screen('Mcp')
    tap('CopyMcpConfiguration')
    state=wait(lambda s:'mcpServers' in s['clipboard'] and json.loads(s['clipboard'])['mcpServers']['skyward']['headers']['Authorization']=='Bearer '+edited_key)
    adb('shell','input','keyevent',4)
    check('edited key is returned in current exported configuration')
    port=int(adb('forward','tcp:0','tcp:47656').strip())
    try:
        req=urllib.request.Request('http://127.0.0.1:'+str(port)+'/mcp',data=json.dumps({'jsonrpc':'2.0','id':1,'method':'tools/list'}).encode(),headers={'Content-Type':'application/json','Host':'127.0.0.1:47656','Authorization':'Bearer '+edited_key},method='POST')
        with urllib.request.urlopen(req,timeout=5) as response:
            check('edited endpoint and key authenticate real MCP requests',len(json.loads(response.read())['result']['tools'])==18)
        req.add_header('Authorization',old_auth)
        try:
            urllib.request.urlopen(req,timeout=5)
        except urllib.error.HTTPError as exc:
            check('old access key is rejected after rotation',exc.code==401)
        else:
            raise AssertionError('Old key still authenticated')
        tap('CopyMcpConfiguration')
        tap('CopyMcpConfigurationText')
        check('configuration dialog copies the current key', json.loads(inspect()['clipboard'])['mcpServers']['skyward']['headers']['Authorization']=='Bearer '+edited_key)
        tap('CopyMcpConfiguration');tap('ShareMcpConfiguration')
        focused=adb('shell','dumpsys','activity','activities')
        check('configuration sharing opens Android sharesheet', 'ChooserActivity' in focused or 'ResolverActivity' in focused)
        return_from_native_activity()
        tap('CopyMcpConfiguration');tap('ExportMcpConfiguration')
        expected=inspect()['clipboard']
        wait(lambda _: exported_config_path(expected))
        download=exported_config_path(expected)
        raw=read_download(download)
        saved=json.loads(raw)['mcpServers']['skyward']
        check('current configuration text exists in Android Download',saved['url'].endswith(':47656/mcp') and saved['headers']['Authorization']=='Bearer '+edited_key)
        modified=int(adb('shell','stat','-c','%Y',shlex.quote(download)).strip())
        names_before=adb('shell','ls','-1','/storage/emulated/0/Download')
        time.sleep(1.1)
        tap('CopyMcpConfiguration');tap('ExportMcpConfiguration')
        wait(lambda _: int(adb('shell','stat','-c','%Y',shlex.quote(download)).strip())>modified and read_download(download)==raw)
        check('re-export updates the same text file', names_before==adb('shell','ls','-1','/storage/emulated/0/Download'))
    finally:
        adb('forward','--remove','tcp:'+str(port))
    back();screen('Settings');tap('Theme { dark: true }')
    tap('Open(Mcp)');tap('CopyMcpConfiguration')
    check('configuration dialog follows dark page theme', inspect()['dark'])
    back();back();screen('Settings');tap('Theme { dark: false }')
    restart_app()
    tap('Open(Settings)');tap('Open(Mcp)');tap('Toggle(Mcp)')
    wait(lambda s:s['mcpEnabled'] and ':47656/mcp' in (s['mcpAddress'] or ''))
    tap('CopyMcpConfiguration')
    state=wait(lambda s:'mcpServers' in s['clipboard'])
    check('manually edited configuration survives restart',json.loads(state['clipboard'])['mcpServers']['skyward']['headers']['Authorization']=='Bearer '+edited_key)
    adb('shell','input','keyevent',4)
    tap('Toggle(Mcp)');wait(lambda s:not s['mcpEnabled'])
    back();back();screen('Home')


def finish():
    events = adb('logcat', '-d', '-b', 'events', '-v', 'epoch', '-s', 'am_anr:I')
    new_anrs = [line for line in events.splitlines() if package in line and
                re.match(r'^\s*\d+\.\d+', line) and float(line.split()[0]) >= run_start_epoch]
    check('Android recorded no ANR for the preview during this run', not new_anrs)
    metadata = adb('shell', 'dumpsys', 'package', package)
    uid = re.search(r'\b(?:userId|appId)=(\d+)', metadata)[1]
    crash_lines = adb('logcat','-d','-b','crash','-v','epoch','--uid='+uid).splitlines()
    crash = '\n'.join(line for line in crash_lines if re.match(r'^\s*\d+\.\d+', line) and float(line.split()[0]) >= run_start_epoch)
    (output/'crash-log.txt').write_text(crash,encoding='utf-8')
    check('no crash for RecoveryActivity', 'com.richkobe.skywardpreview.RecoveryActivity' not in crash and 'skyward_android_preview' not in crash)
    (output/('result.json' if args.section == 'all' else 'result-' + args.section + '.json')).write_text(json.dumps({'checks':checks,'package':package,'renderer':'skyward-ui::App','count':len(checks),'section':args.section,'serial':args.serial,'physicalDevice':not bool(args.serial and args.serial.startswith('emulator-'))},ensure_ascii=False,indent=2),encoding='utf-8')
    print('Completed',len(checks),'checks.',flush=True)


def validate_menus_and_downloads():
    download = '/storage/emulated/0/Download/'

    def names():
        return set(adb('shell', 'ls', '-1', download).splitlines())

    def exported(action, secret='', error=False):
        before = names()
        tap(action)
        wait(lambda _: any(n.startswith('Skyward-logs-') and n.endswith('.zip') for n in names() - before))
        name, = [n for n in names() - before if n.startswith('Skyward-logs-') and n.endswith('.zip')]
        raw = adb('exec-out', 'cat', download+name, binary=True)
        with zipfile.ZipFile(io.BytesIO(raw)) as archive:
            assert archive.testzip() is None
            device = json.loads(archive.read('device.json'))
            state = json.loads(archive.read('ui-status.json'))
            check('ZIP contains current host version and actual Android model', device['appVersion']==version and device['model']==adb('shell','getprop','ro.product.model').strip())
            check('ZIP in owner Download contains app logs and kernel availability', device['destination']==download and 'android-app.log' in archive.namelist() and 'kernel-status.txt' in archive.namelist())
            if error:
                check('one-tap error export records the failed action', bool(state['logs']['lastError']))
            if secret:
                check('diagnostic entries omit the live MCP token', all(secret.encode() not in archive.read(n) for n in archive.namelist()))

    s = inspect()
    check('fresh preview uses full-screen gestures', not s['navigationButtons'])
    tap('CaptureMenu'); s = wait(lambda s:s['captureMenu'])
    check('capture menu displays at its final position with both actions available', s['captureProgress'][1]==1 and {'CaptureScreenshot','CaptureGif'} <= {h['action'] for h in s['hits']})
    capture('capture-menu')
    back(); wait(lambda s: not s['captureMenu'] and s['screen']=='Home')
    check('Back closes just the capture menu')
    ball = find('CaptureMenu')
    swipe(ball['x']+ball['w']/2, ball['y']+ball['h']/2, s['width']*.09, s['height']*.5, 100)
    wait(lambda state: state['ballX'] < .2 and not state['captureMenu'])
    check('a quick floating-ball drag changes its position without opening the menu')
    validate_control_centre()

    tap('Open(Decrypt)'); screen('Decrypt')
    if inspect()['data'].startswith('Locked'):
        check('the floating shortcut leaves the digit keypad unobstructed', not any(h['action']=='CaptureMenu' for h in inspect()['hits']))
        for digit in '0000': tap("Type(Char('"+digit+"'))")
        tap('Type(Enter)'); wait(lambda s:s['popup'] is not None)
        capture('error-export'); exported('ExportDiagnosticLogs', error=True)
        for digit in '1234': tap("Type(Char('"+digit+"'))")
        tap('Type(Enter)'); wait(lambda s:s['data']=='Open')
        check('the demo keypad accepts the correct PIN after an error export')
    if inspect()['screen'] == 'Decrypt': back()
    screen('Home')

    tap('Open(Advanced)');tap('Open(Files)');screen('Files')
    check('file manager starts at owner root', inspect()['diagnostics']['files']['path'].rstrip('/')=='/storage/emulated/0')
    tap('Open(FileTools)');check('three-line button opens over the file manager', inspect()['diagnostics']['ui']['fileMenu']=='FileTools' and inspect()['screen']=='Files');capture('file-menu')
    tap('Open(FileSort)');capture('sort-menu');tap('SetFileSort(Size)')
    check('sort applies in place and closes the menu', inspect()['diagnostics']['files']['sort']=='Size' and inspect()['diagnostics']['ui']['fileMenu'] is None)
    tap('OpenEntry(0)')
    check('opening a folder keeps it inside the owner root', inspect()['diagnostics']['files']['path'].rstrip('/').startswith('/storage/emulated/0/'))
    back(); wait(lambda s:s['diagnostics']['files']['path'].rstrip('/')=='/storage/emulated/0')
    back(); screen('Advanced');back();screen('Home')
    tap('Open(Install)');tap('Open(Choose(Storage))');screen('Choose(Storage)')
    check('file picker starts at owner storage root', inspect()['diagnostics']['files']['pickerPath']=='')
    tap('Open(FileTools)');tap('Open(FileSort)');tap('SetFileSort(Name)')
    check('picker sort keeps the picker open', inspect()['screen']=='Choose(Storage)' and inspect()['diagnostics']['files']['sort']=='Name')
    back();back();screen('Home')

    tap('Open(Settings)');tap('Open(Mcp)');tap('Toggle(Mcp)');wait(lambda s:s['mcpEnabled'] and s['mcpAddress'])
    tap('CopyMcpConfiguration');s=wait(lambda s:s['popup'] is not None and s['systemClipboardVerified'])
    check('APK configuration popup offers copy, OS share and export', {'CopyMcpConfigurationText','ShareMcpConfiguration','ExportMcpConfiguration','ClosePopup'} <= {h['action'] for h in s['hits']})
    expected = s['clipboard']; token=json.loads(expected)['mcpServers']['skyward']['headers']['Authorization'].removeprefix('Bearer ')
    tap('CopyMcpConfigurationText');check('copy closes its menu',inspect()['popup'] is None)
    tap('CopyMcpConfiguration');tap('ShareMcpConfiguration')
    check('share opens Android chooser', bool(re.search('ChooserActivity|ResolverActivity',adb('shell','dumpsys','activity','activities'))))
    return_from_native_activity(); screen('Mcp')
    base=download+'skyward-mcp.txt'
    old_base=read_download(base) if 'skyward-mcp.txt' in names() else None
    tap('CopyMcpConfiguration');tap('ExportMcpConfiguration')
    wait(lambda _: exported_config_path(expected))
    path=exported_config_path(expected)
    if path != base:
        check('a filename collision preserves the previous configuration',old_base is not None and read_download(base)==old_base)
    saved=ET.fromstring(adb('exec-out','run-as',package,'cat','shared_prefs/download-exports.xml'))
    check('the remembered Download name matches the file containing this session configuration', saved.findtext("string[@name='skyward-mcp.txt.display']")==path.rsplit('/',1)[1])
    modified = int(adb('shell','stat','-c','%Y',shlex.quote(path)))
    before=names();time.sleep(1.1);tap('CopyMcpConfiguration');tap('ExportMcpConfiguration')
    wait(lambda _: int(adb('shell','stat','-c','%Y',shlex.quote(path))) > modified)
    check('MCP file updates in place in owner Download', names()==before and read_download(path)==expected)
    back();screen('Settings');tap('Open(Logs)');screen('Logs')
    hit=find('ExportLogs');s=inspect()
    check('manual export is above the bottom gesture area',hit['y']+hit['h']<=s['height']-24 and s['diagnostics']['logs']['targetIndex']==1)
    capture('diagnostic-download');exported('ExportLogs',secret=token)
    back();screen('Settings');tap('Open(Mcp)');tap('Toggle(Mcp)');wait(lambda s:not s['mcpEnabled']);back();screen('Settings')
    tap('Open(About)');screen('About');capture('about-support');back();back();screen('Home')

    tap('Open(Modules)'); screen('Modules')
    modules_before = json.loads(inspect()['modules'])
    check('preview lists the sample Root modules', bool(modules_before))
    capture('native-modules')
    tap('ModuleServed(0)', accept=False)
    check('changing a module asks for confirmation', any(h['action']=='ConfirmDestructive' for h in inspect()['hits']))
    tap('ClosePopup')
    check('cancelling keeps the module state', json.loads(inspect()['modules']) == modules_before)
    end = len(modules_before)-1
    check('sample inventory spans multiple screens',end>=13)
    tap(f'ModuleRemoved({end})',accept=False);tap('ClosePopup')
    check('last item can be reached and cancellation leaves every record intact', json.loads(inspect()['modules'])==modules_before)
    capture('modules-last');find('ModuleFile(Storage)')
    back(); screen('Home'); tap('Open(Settings)');tap('Open(OperationSecurity)')
    capture('native-security');tap('Toggle(OperationConfirm)')
    check('optional confirmation can be turned off',not inspect()['diagnostics']['settings']['operationConfirmation'])
    back();back();screen('Home');tap('Open(Modules)');tap('ModuleServed(0)',accept=False)
    check('optional module toggle applies without an extra prompt',not inspect()['popup'] and json.loads(inspect()['modules'])[0]['disabled']!=modules_before[0]['disabled'])
    tap('ModuleServed(0)');tap('ModuleRemoved(0)',accept=False);wait(lambda s:s['popup'] is not None);tap('ClosePopup')
    check('removal still asks with optional prompts off',json.loads(inspect()['modules'])==modules_before)
    back();tap('Open(Settings)');tap('Open(OperationSecurity)');tap('Toggle(OperationConfirm)');back();screen('Settings')
    if not inspect()['diagnostics']['wlan']['remember']: tap('Toggle(RememberWlan)')
    if not inspect()['diagnostics']['wlan']['autoConnect']: tap('Toggle(AutoWlan)')
    back(); screen('Home'); tap('Open(Wlan)'); tap('JoinNetwork(0)'); screen('WlanPassword')
    for letter in 'skywardx': tap("Type(Char('"+letter+"'))")
    tap('Type(Enter)'); screen('Wlan')
    wait(lambda state: state['diagnostics']['wlan']['savedCount'] == 1)
    back(); screen('Home'); tap('Open(Settings)')
    find('Toggle(AutoWlan)'); capture('native-wifi-settings')
    tap('ForgetWlan'); wait(lambda state: state['popup'] is not None)
    capture('native-wifi-clear-confirmation'); tap('ClosePopup')
    check('cancelling Clear Wi-Fi keeps the saved demo network', inspect()['diagnostics']['wlan']['savedCount'] == 1)
    back(); screen('Home')



def validate_reset():
    def word(value):
        for letter in value:
            tap("Type(Char('" + letter + "'))")

    def home():
        for _ in range(12):
            if inspect()['screen'] == 'Home':
                return
            back()
        raise AssertionError('Unable to return Home')

    check('reset fixture begins without an operation password', not inspect()['security']['configured'])
    modules_before = adb('exec-out', 'run-as', package, 'cat', 'files/modules.json')
    backups_before = adb('exec-out', 'run-as', package, 'cat', 'files/backups.json')
    tap('Open(Settings)');tap('Theme { dark: true }')
    tap('Open(OperationSecurity)');tap('SetOperationPassword');screen('OperationPassword')
    check('unset password has no forgot-password option', not any(h['action']=='ForgotOperationPassword' for h in inspect()['hits']))
    word('001234');tap('Type(Enter)')
    check('repeat-new-password step has no forgot-password option', not any(h['action']=='ForgotOperationPassword' for h in inspect()['hits']))
    word('001234');tap('Type(Enter)');screen('OperationSecurity')
    tap('SetOperationPassword');screen('OperationPassword')
    check('configured password verification offers forgot-password', any(h['action']=='ForgotOperationPassword' for h in inspect()['hits']))
    capture('native-forgot-password')
    tap('ForgotOperationPassword');screen('Settings')
    check('forgot-password opens settings without clearing the password', inspect()['security']['configured'])
    tap('AskResetSettings')
    check('reset all settings asks for confirmation', inspect()['popup'] is not None)
    capture('native-reset-settings-confirmation')
    tap('ClosePopup')
    check('cancel reset keeps the credential and preferences', inspect()['security']['configured'] and inspect()['dark'])
    tap('AskResetSettings');tap('ConfirmResetSettings')
    wait(lambda s:not s['security']['configured'] and abs(s['brightness']-.1)<.001 and s['ball'])
    check('confirmed reset clears the password and restores brightness and ball defaults', not inspect()['dark'])
    check('reset preserves module and backup data',
          adb('exec-out','run-as',package,'cat','files/modules.json')==modules_before and
          adb('exec-out','run-as',package,'cat','files/backups.json')==backups_before)
    prefs = adb('exec-out','run-as',package,'cat','shared_prefs/mcp-connection.xml')
    check('reset removes manually saved MCP endpoint and key', 'name="address"' not in prefs and 'name="key"' not in prefs)
    restart_app(dismiss_notice=True)
    check('reset survives restart and reenables the preview notice', not inspect()['security']['configured'] and inspect()['ball'] and abs(inspect()['brightness']-.1)<.001)
    tap('Open(Settings)');tap('Open(OperationSecurity)');tap('SetOperationPassword');screen('OperationPassword')
    check('forgot-password disappears after the credential is reset', not any(h['action']=='ForgotOperationPassword' for h in inspect()['hits']))
    home()

def validate_relabel():
    check('relabel fixture starts without an operation password', not inspect()['security']['configured'])
    tap('Open(Decrypt)');screen('Decrypt')
    if inspect()['data'].startswith('Locked'):
        for digit in '1234':
            tap("Type(Char('" + digit + "'))")
        tap('Type(Enter)');wait(lambda s:s['data']=='Open')
    back();screen('Home')
    tap('Open(Wipe)');screen('Wipe')
    tap('WipeItem(All)')
    confirm('Confirm(Wipe)')
    wait(lambda s:s['screen']=='Erase' and s['work'] is None and 'Some(Ok(()))' in s['erase'])
    check('simulated full wipe keeps the demo data partition usable', inspect()['data']=='Open')
    capture('simulated-wipe-complete')
    # Erase replaces the navigation stack; its explicit Return Home row is
    # the supported exit. Hardware Back has no previous page to return to.
    tap('Dismiss')
    check('completed simulated wipe returns Home using its visible action', screen('Home')['data']=='Open')
    screen('Home');tap('Open(Advanced)');tap('Open(Relabel)');screen('Relabel')
    capture('selinux-before-repair')
    confirm('Confirm(Relabel)')
    wait(lambda s:s['screen']=='Relabel' and s['work'] is None and s['diagnostics']['filesystems']['relabel'])
    check('SELinux repair actually starts and completes after demo wipe without erasing data', inspect()['data']=='Open')
    capture('selinux-repair-complete')
    for _ in range(8):
        if inspect()['screen']=='Home':
            break
        back()
    screen('Home')


if __name__ == '__main__':
    prepare()
    if args.section == 'all':
        validate_keypad_and_shade()
        validate_wifi()
        validate_interface()
        validate_mcp()
    elif args.section == 'wifi':
        validate_wifi()
    elif args.section == 'mcp':
        validate_mcp()
    elif args.section == 'feedback':
        validate_feedback()
    elif args.section == 'connection':
        validate_connection()
    elif args.section == 'menus':
        validate_menus_and_downloads()
    elif args.section == 'relabel':
        validate_relabel()
    else:
        validate_reset()
    finish()
