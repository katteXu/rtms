"""Send demonstration telemetry to the Bevy viewer. Python standard library only."""
import json
import math
import socket
import time

sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
start = time.monotonic()
try:
    while True:
        elapsed = time.monotonic() - start
        packet = {
            "running": True,
            "frequency_hz": 10.0,
            "intensity_percent": 65.0,
            "pulses": int(elapsed * 10),
            "elapsed_seconds": elapsed,
            "target": [-0.65 + math.sin(elapsed * 0.2) * 0.1, 0.85, 0.6],
            "angle_degrees": 15.0 + math.sin(elapsed * 0.3) * 10,
        }
        sock.sendto(json.dumps(packet).encode(), ("127.0.0.1", 19780))
        time.sleep(1 / 30)
except KeyboardInterrupt:
    pass
finally:
    sock.close()
