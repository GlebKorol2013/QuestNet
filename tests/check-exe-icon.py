"""Check that all ICO image resources are embedded in a built Windows EXE.
Requires pefile. Usage: python tests/check-exe-icon.py path/to/questnet.exe
"""
import struct
import sys
from pathlib import Path
import pefile
root = Path(__file__).resolve().parents[1]
ico = (root / 'src-tauri/icons/icon.ico').read_bytes()
count = struct.unpack_from('<H', ico, 4)[0]
expected = []
for i in range(count):
    width, height, _, _, _, _, size, offset = struct.unpack_from('<BBBBHHII', ico, 6 + i*16)
    expected.append((width or 256, height or 256, ico[offset:offset+size]))
pe = pefile.PE(sys.argv[1])
actual = []
for resource in pe.DIRECTORY_ENTRY_RESOURCE.entries:
    if resource.id == 3:  # RT_ICON
        for icon in resource.directory.entries:
            for language in icon.directory.entries:
                data = pe.get_data(language.data.struct.OffsetToData, language.data.struct.Size)
                actual.extend((w, h) for w, h, contents in expected if contents == data)
assert sorted(actual) == sorted((w, h) for w, h, _ in expected), 'EXE icon does not match the current ICO!'
print('EXE embeds the rounded icon at all ICO sizes:', sorted(actual))
