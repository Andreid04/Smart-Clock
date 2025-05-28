from flask import Flask, render_template, jsonify
import socket
import threading
import time
from datetime import datetime

app = Flask(__name__)

sensor_data = {"temp": None, "hum": None}
data_log = []

PICO_IP = "169.254.1.1"
PICO_PORT = 6000

def fetch_sensor_data():
    while True:
        try:
            with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
                s.settimeout(None)
                s.connect((PICO_IP, PICO_PORT))
                s.sendall(b"get_data\n")
                data = s.recv(1024).decode("utf-8").strip()
                print(f"Received: {data}")
                if "temp" in data and "hum" in data:
                    parts = data.replace("temp:", "").replace("hum:", "").split()
                    temp = float(parts[0])
                    hum = float(parts[1])
                    sensor_data["temp"] = temp
                    sensor_data["hum"] = hum

                    now = datetime.now().strftime("%H:%M:%S")
                    data_log.append({"time": now, "temp": temp, "hum": hum})
                    data_log[:] = data_log[-100:]  # Keep only last 100 entries
        except Exception as e:
            print(f"Error fetching data: {e}")
        time.sleep(2)

@app.route("/")
def index():
    return render_template("index.html")

@app.route("/api/data")
def api_data():
    return jsonify({
        "temp": sensor_data["temp"],
        "hum": sensor_data["hum"],
        "log": data_log
    })

@app.route("/api/sync_time")
def sync_time():
    try:
        now = datetime.now().strftime("%Y-%m-%d %H:%M:%S")
        with socket.create_connection((PICO_IP, PICO_PORT), timeout=None) as s:
            s.sendall(b"get_time\n")
            s.sendall(now.encode())
        return jsonify({"status": "ok", "time_sent": now})
    except Exception as e:
        print("Error sending time:", e)
        return jsonify({"status": "error", "message": str(e)})

if __name__ == "__main__":
    threading.Thread(target=fetch_sensor_data, daemon=True).start()
    app.run(debug=True)
