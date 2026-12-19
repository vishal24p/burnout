export default function openHistoryConfirmation() {
  const dialog = document.querySelector("#delete-confirm");
  const confirm = document.querySelector("#confirm-word");
  const button = document.querySelector("#delete-action");
  dialog.showModal();
  confirm.addEventListener("input", () => {
    button.disabled = confirm.value !== "DELETE";
  });
}
