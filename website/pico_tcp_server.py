import socket
import datetime

HOST = '0.0.0.0'   # Listen on all interfaces (LAN)
PORT = 6000        # Match this with what Pico connects to

def run_tcp_server():
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind((HOST, PORT))
        s.listen()
        print(f"[TCP] Server listening on {HOST}:{PORT}...")

        while True:
            conn, addr = s.accept()
            with conn:
                print(f"[TCP] Connection from {addr}")
                data = conn.recv(64).decode().strip()
                print(f"[TCP] Received: {data}")

                if data == "time?":
                    now = datetime.datetime.utcnow().strftime("%Y-%m-%dT%H:%M:%S")
                    conn.sendall(now.encode())
                elif "," in data:
                    # Assume format "temp,hum"
                    temp, hum = data.split(",", 1)
                    print(f"[TCP] Temp: {temp}°C, Humidity: {hum}%")
                    # Optional: forward to Flask HTTP server via requests.post
                    # e.g. requests.post('http://127.0.0.1:5000/update', json={"temperature": temp, "humidity": hum})
                else:
                    print("[TCP] Unknown message")
