import { w as writable } from "./index.js";
import "@tauri-apps/api/core";
import "firebase/auth";
import "firebase/database";
import "firebase/app";
const session = writable({ status: "loading" });
export {
  session as s
};
