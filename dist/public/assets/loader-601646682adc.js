import init from "/assets/public/ibadah-5e8a6b17da58.js";
const loading = document.getElementById("loading");
const failed = document.getElementById("failed");
try {
  await init({ module_or_path: "/assets/public/ibadah-44dbf9e351e3.wasm" });
  loading.remove();
} catch (error) {
  console.error(error);
  loading.hidden = true;
  failed.hidden = false;
}
