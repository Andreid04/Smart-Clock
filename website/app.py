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

# Send time to Pico using TCP
def send_time_to_pico(retry_delay=5):
    now = datetime.now().strftime("%Y-%m-%d %H:%M:%S")
    attempt = 1
    while True:
        try:
            with socket.create_connection((PICO_IP, PICO_PORT), timeout=None) as s:
                s.sendall(b"get_time\n")
                s.sendall(now.encode())
            print(f"[✓] Time sync successful on attempt {attempt}: {now}")
            break
        except Exception as e:
            print(f"[!] Attempt {attempt} failed to sync time: {e}")
            attempt += 1
            time.sleep(retry_delay)
    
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

# Sync time every 2 hours
def auto_time_sync():
    time.sleep(10)
    print("[⏳] Performing initial time sync...")
    send_time_to_pico()  # Sync at app start
    while True:
        time.sleep(7200)  # 2 hours
        print("[🕒] Performing scheduled time sync...")
        send_time_to_pico()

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
    return jsonify(send_time_to_pico())

if __name__ == "__main__":
    threading.Thread(target=fetch_sensor_data, daemon=True).start()
    threading.Thread(target=auto_time_sync, daemon=True).start()
    app.run(debug=True)
