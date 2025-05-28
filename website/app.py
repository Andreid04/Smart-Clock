from flask import Flask, render_template, request
import datetime

app = Flask(__name__)

# Store values sent from Pico
latest_temp = None
latest_hum = None
last_updated = None

@app.route('/')
def index():
    return render_template(
        'index.html',
        temp=latest_temp,
        hum=latest_hum,
        updated=last_updated
    )

@app.route('/update', methods=['POST'])
def update():
    global latest_temp, latest_hum, last_updated
    data = request.json
    latest_temp = data.get('temperature')
    latest_hum = data.get('humidity')
    last_updated = datetime.datetime.now().strftime("%Y-%m-%d %H:%M:%S")
    return {'status': 'ok'}

if __name__ == '__main__':
    app.run(host='0.0.0.0', port=5000)
