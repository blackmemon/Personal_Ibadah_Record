import init from "/assets/protected/ibadah-492a69aed4ba.js";
const loading = document.getElementById("loading");
const failed = document.getElementById("failed");
try {
  await init({ module_or_path: "/assets/protected/ibadah-a2cf7b8904a2.wasm" });
  loading.remove();
} catch (error) {
  console.error(error);
  loading.hidden = true;
  failed.hidden = false;
}
