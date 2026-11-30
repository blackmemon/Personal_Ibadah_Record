import init from "/assets/protected/ibadah-fa1ecf4c2bda.js";
const loading = document.getElementById("loading");
const failed = document.getElementById("failed");
try {
  await init({ module_or_path: "/assets/protected/ibadah-6d091cb531b5.wasm" });
  loading.remove();
} catch (error) {
  console.error(error);
  loading.hidden = true;
  failed.hidden = false;
}
