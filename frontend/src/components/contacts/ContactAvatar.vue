<script setup lang="ts">
import { ref, watch } from 'vue'
import type { Contact } from '@/api/types'
import { useContactsStore } from '@/stores/contacts'
import { avatarColor, initials } from '@/utils/contact'

/** Round avatar with the contact's photo (loaded when shown), otherwise with initials */
const props = defineProps<{ contact: Contact; size: number }>()

const contacts = useContactsStore()
const photo = ref<string | undefined>()

watch(
  () => [props.contact.id, props.contact.updated_at, props.contact.has_photo] as const,
  async ([id, , hasPhoto]) => {
    photo.value = hasPhoto ? contacts.photos.get(id) : undefined
    if (hasPhoto && !photo.value) {
      try {
        const p = await contacts.fetchPhoto(id)
        if (props.contact.id === id) photo.value = p
      } catch { /* photo is optional */ }
    }
  },
  { immediate: true },
)
</script>

<template>
  <v-avatar :size="size" :color="photo ? undefined : avatarColor(contact)">
    <v-img v-if="photo" :src="photo" cover alt="" @error="photo = undefined" />
    <span v-else class="text-white" :class="size >= 72 ? 'text-headline-medium' : 'text-label-large'">{{ initials(contact) }}</span>
  </v-avatar>
</template>
