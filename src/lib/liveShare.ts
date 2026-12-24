import { api } from "./api";
import { config, saveConfigNow } from "./config.svelte";

/** Sets whether friends see live timing while it's shared, now and next time. */
export async function showLiveToFriends(friends: boolean) {
  config.value.online.friends.live = friends;
  await saveConfigNow();
  await api.liveShareSetFriends(friends);
}
