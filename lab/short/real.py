# Runs kit's own tests against a real Studio, with a booking at the desk. usage: real.py <name of the test> [place] [alone]
import sys, os, subprocess; HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, os.path.dirname(HERE))
from turn import turn
args = [a for a in sys.argv[1:] if a != 'alone']; big = {'big': 'C:/tmp/kit-new/short/real-harmless.rbxl'}
place = big.get(args[1], args[1]) if len(args) > 1 else os.path.dirname(HERE) + '/saved.rbxl'
env = {**os.environ, 'KIT_HOME': 'C:\\tmp\\kit-new\\short\\home', 'KIT_PLACE': place}
subprocess.run(['cargo', 'test', '--release', '--no-run'], cwd=HERE + '/../..', check=True, creationflags=0x4000)
with turn(gb=1.8, minutes=4, who='short', alone='alone' in sys.argv): sys.exit(subprocess.run(['cargo', 'test', '--release', '--quiet', args[0], '--', '--ignored', '--nocapture', '--test-threads=1'], cwd=HERE + '/../..', env=env).returncode)
