const status = document.getElementById("status");
const out = document.getElementById("model");
const events = new EventSource("/events");
events.addEventListener("model", (e) => {
  status.textContent = "live";
  out.textContent = JSON.stringify(JSON.parse(e.data), null, 2);
});
events.onerror = () => {
  status.textContent = "disconnected";
};
