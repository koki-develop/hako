const { app, BrowserWindow } = require("electron");
app.whenReady().then(() => {
  const window = new BrowserWindow({ width: 900, height: 700, x: 60, y: 60 });
  window.loadURL(process.env.PROBE_URL);
  app.focus({ steal: true });
});
