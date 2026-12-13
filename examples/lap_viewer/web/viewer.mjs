// Presentation only. Never interpret a car name or file name as markup.
const id = name => document.getElementById(name);
const text = (name, value) => { id(name).textContent = value; };

function select(car, selected) {
  for (const row of id("standings").rows) {
    row.classList.toggle("active", row === selected);
    row.querySelector("button").setAttribute("aria-pressed", row === selected);
  }
  text("detail", car.car);
  const body = id("laps");
  body.replaceChildren();
  for (const lap of car.laps) {
    const row = body.insertRow();
    if (lap[2] === "BEST") row.className = "best";
    for (const value of lap) row.insertCell().textContent = value;
  }
  body.parentElement.parentElement.scrollTop = 0;
}

function show({cars, total}, name) {
  text("filename", name);
  text("leader", cars[0].car);
  text("time", cars[0].best);
  text("count", cars.length);
  text("total", total);
  const body = id("standings");
  body.replaceChildren();
  for (const [i, car] of cars.entries()) {
    const row = body.insertRow();
    row.insertCell().textContent = i + 1;
    const button = document.createElement("button");
    button.textContent = car.car;
    row.insertCell().append(button);
    for (const field of [car.best, car.mean, car.gap]) row.insertCell().textContent = field;
    row.addEventListener("click", () => select(car, row));
  }
  select(cars[0], body.rows[0]);
  id("session").hidden = false;
}

// A new file cancels the previous read/worker. Keep the previous result on failure.
let worker, timer;
function open(file) {
  if (worker) {
    worker.onmessage = worker.onerror = null;
    worker.terminate();
  }
  clearTimeout(timer);
  text("progress", "Reading session…");
  text("error", "");
  function finish(error) {
    clearTimeout(timer);
    if (worker) {
      worker.onmessage = worker.onerror = null;
      worker.terminate();
      worker = null;
    }
    text("progress", "");
    text("error", error || "");
  }
  try {
    worker = new Worker("./engine.mjs", {type: "module"});
    worker.onmessage = ({data}) => {
      finish(data.error);
      if (!data.error) show(data, file?.name || "sample.csv");
    };
    worker.onerror = () => finish("Could not start the browser engine. Serve the complete folder over HTTP.");
    timer = setTimeout(() => finish("This session took too long to load."), 15000);
    worker.postMessage(file);
  } catch {
    finish("Serve the complete viewer folder over HTTP and enable module workers.");
  }
}

id("open").onclick = () => id("file").click();
id("sample").onclick = () => open(null);
id("file").onchange = e => {
  const file = e.target.files[0];
  if (file) open(file);
  e.target.value = "";
};
open(null);
