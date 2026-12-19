import { writable } from "svelte/store";

export const displayName = writable(null);
let invoke;
let profile;

export function configureProfile(nativeInvoke) {
  invoke = nativeInvoke;
  profile = undefined;
  displayName.set(null);
}

export function loadProfile() {
  if (!invoke) return Promise.resolve(null);
  if (profile) return profile;
  const loading = invoke("profile_name", { name: null })
    .then((name) => {
      if (profile === loading) displayName.set(name);
      return name;
    })
    .catch((error) => {
      if (profile === loading) profile = undefined;
      throw error;
    });
  profile = loading;
  return loading;
}

export async function saveProfile(value) {
  const name = await invoke("profile_name", { name: value });
  profile = Promise.resolve(name);
  displayName.set(name);
  return name;
}
