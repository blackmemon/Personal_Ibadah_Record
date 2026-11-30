import init from "/assets/public/ibadah-31884fb3967e.js";
const loading = document.getElementById("loading");
const failed = document.getElementById("failed");
try {
  await init({ module_or_path: "/assets/public/ibadah-15b2594988d8.wasm" });
  loading.remove();
} catch (error) {
  console.error(error);
  loading.hidden = true;
  failed.hidden = false;
}
