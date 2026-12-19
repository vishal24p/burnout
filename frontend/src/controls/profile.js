import { el } from "./dom.js";

export function createProfile(invoke, page) {
  let profile;
  let setupName;
  const loadProfile = () =>
    (profile ||= invoke("profile_name", { name: null }).catch((error) => {
      profile = null;
      throw error;
    }));

  function nameForm(onSaved, inline = false) {
    const form = el("form", "burnout-name-form");
    const field = el("label", null, inline ? null : "Your name");
    const input = el("input");
    input.required = true;
    if (inline) input.setAttribute("aria-label", "Your name");
    input.autocomplete = "name";
    input.name = "name";
    field.append(input);
    const save = el("button", null, "Save name");
    save.type = "submit";
    const status = el("span", "burnout-name-status");
    const message = (text, error = false) => {
      status.setAttribute("role", error ? "alert" : "status");
      status.textContent = text;
    };
    const commit = async () => {
      if (save.disabled) return false;
      if (!input.value.trim()) {
        message("Enter your name.", true);
        input.focus();
        return false;
      }
      save.disabled = input.readOnly = true;
      try {
        const name = await invoke("profile_name", { name: input.value });
        profile = Promise.resolve(name);
        input.value = name;
        onSaved(name);
        message("Name saved.");
        return true;
      } catch {
        message(
          "Could not save your name. Use 1–60 characters and try again.",
          true,
        );
        return false;
      } finally {
        save.disabled = input.readOnly = false;
      }
    };
    form.addEventListener("submit", (event) => {
      event.preventDefault();
      void commit();
    });
    form.append(field, save, status);
    const ready = inline
      ? Promise.resolve(null)
      : loadProfile()
          .then((name) => {
            if (name && !input.value && !input.readOnly) input.value = name;
            return name;
          })
          .catch(() => null);
    return { form, input, save, status, commit, ready };
  }

  function wireProfile() {
    const account = document.querySelector("#burnout-account");
    const identity = account.querySelector(".burnout-account-identity");
    const nameText = identity.querySelector(".burnout-account-name");
    const pencil = identity.querySelector(".burnout-edit-name");
    const tooltip = document.querySelector("#burnout-account-tooltip");
    let savedName;
    let edit;
    const showName = (name) => {
      savedName = name;
      nameText.textContent = name || "Add your name";
      tooltip.textContent = name || "Account";
    };
    const stopEditing = (focus) => {
      if (!edit || (edit.save.disabled && !focus)) return;
      edit.form.hidden = true;
      identity.hidden = false;
      if (focus && account.matches(":popover-open")) pencil.focus();
    };
    const refreshName = () =>
      loadProfile()
        .then(showName)
        .catch(() => {});
    void refreshName();
    pencil.addEventListener("click", () => {
      if (!edit) {
        edit = nameForm((name) => {
          showName(name);
          stopEditing(true);
        }, true);
        const cancel = el("button", null, "Cancel");
        cancel.type = "button";
        cancel.onclick = () => {
          if (!edit.save.disabled) stopEditing(true);
        };
        edit.form.insertBefore(cancel, edit.status);
        edit.form.addEventListener("keydown", (event) => {
          if (event.key !== "Escape") return;
          event.preventDefault();
          event.stopPropagation();
          if (!edit.save.disabled) stopEditing(true);
        });
        identity.after(edit.form);
      }
      edit.status.textContent = "";
      edit.input.value = savedName || "";
      identity.hidden = true;
      edit.form.hidden = false;
      edit.input.focus();
      edit.input.select();
    });
    account.addEventListener("beforetoggle", ({ newState }) => {
      if (newState === "closed") stopEditing(false);
      else if (!profile) void refreshName();
    });
    if (page === "21" || page === "39") {
      setupName = nameForm(showName);
      document.querySelector(".op-panel").before(setupName.form);
    }
  }

  async function ensureName() {
    try {
      if (await loadProfile()) return true;
    } catch {}
    return setupName?.commit();
  }

  return { wireProfile, ensureName, needsName: () => Boolean(setupName) };
}
