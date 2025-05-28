const tempCtx = document.getElementById('tempChart').getContext('2d');
const humCtx = document.getElementById('humChart').getContext('2d');

const tempChart = new Chart(tempCtx, {
    type: 'line',
    data: {
        labels: [],
        datasets: [{
            label: 'Temperature (°C)',
            data: [],
            borderColor: 'red',
            fill: false
        }]
    },
    options: { scales: { y: { beginAtZero: true }} }
});

const humChart = new Chart(humCtx, {
    type: 'line',
    data: {
        labels: [],
        datasets: [{
            label: 'Humidity (%)',
            data: [],
            borderColor: 'blue',
            fill: false
        }]
    },
    options: { scales: { y: { beginAtZero: true }} }
});

async function updateData() {
    const res = await fetch("/api/data");
    const data = await res.json();

    document.getElementById("temp").textContent = data.temp ?? "--";
    document.getElementById("hum").textContent = data.hum ?? "--";

    const labels = data.log.map(entry => entry.time);
    const temps = data.log.map(entry => entry.temp);
    const hums = data.log.map(entry => entry.hum);

    tempChart.data.labels = labels;
    tempChart.data.datasets[0].data = temps;
    tempChart.update();

    humChart.data.labels = labels;
    humChart.data.datasets[0].data = hums;
    humChart.update();
}

setInterval(updateData, 2000);
