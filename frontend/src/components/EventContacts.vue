<script setup lang="ts">
// Contacts linked to an event, with buttons to call them, send a text message or write an email.
// With several numbers or addresses, the button opens a menu to choose one.
import { computed, watch } from 'vue'
import type { Contact, TypedValue } from '@/api/types'
import { useContactsStore } from '@/stores/contacts'
import { useNotifyStore } from '@/stores/notify'
import { avatarColor, initials, mailHref, realName, smsHref, telHref, typeLabel } from '@/utils/contact'

const props = defineProps<{ ids: string[] }>()
const contacts = useContactsStore()
const notify = useNotifyStore()

watch(
  () => props.ids,
  (ids) => {
    if (ids.length) contacts.ensureLoaded(ids).catch((e) => notify.fail(e))
  },
  { immediate: true },
)

/** Linked contacts that still exist, in the event's order */
const linked = computed(() => props.ids.map((id) => contacts.byId.get(id)).filter((c): c is Contact => !!c))

interface Action {
  key: string
  icon: string
  title: string
  values: TypedValue[]
  href: (value: string) => string
  phone: boolean
}

/** Text messages preferably to mobile numbers */
const mobileFirst = (phones: TypedValue[]) => [
  ...phones.filter((p) => p.type === 'mobile'),
  ...phones.filter((p) => p.type !== 'mobile'),
]

function actions(c: Contact): Action[] {
  return [
    { key: 'call', icon: 'mdi-phone-outline', title: 'contact.call', values: c.phones, href: telHref, phone: true },
    { key: 'sms', icon: 'mdi-message-text-outline', title: 'contact.message', values: mobileFirst(c.phones), href: smsHref, phone: true },
    { key: 'email', icon: 'mdi-email-outline', title: 'contact.writeEmail', values: c.emails, href: mailHref, phone: false },
  ].filter((a) => a.values.length > 0)
}
</script>

<template>
  <div v-if="linked.length" class="d-flex ga-4 mt-4 align-start">
    <v-icon icon="mdi-account-multiple-outline" class="text-medium-emphasis mt-2" :title="$t('event.contacts')" />
    <div class="flex-grow-1" style="min-width: 0">
      <div v-for="c in linked" :key="c.id" class="contact d-flex align-center ga-3" data-testid="event-contact">
        <router-link :to="{ name: 'contacts', query: { id: c.id } }" class="d-flex align-center ga-3 name-link" :title="$t('event.openContact')">
          <v-avatar size="32" :color="avatarColor(c)" class="text-label-large text-white">{{ initials(c) }}</v-avatar>
          <span class="text-body-large text-truncate">{{ realName(c) }}</span>
        </router-link>
        <v-spacer />
        <template v-for="a in actions(c)" :key="a.key">
          <v-btn
            v-if="a.values.length === 1" :icon="a.icon" variant="text" size="small" :href="a.href(a.values[0].value)"
            :title="`${$t(a.title)}: ${a.values[0].value}`" :aria-label="`${$t(a.title)}: ${realName(c)}`"
          />
          <v-menu v-else location="bottom end">
            <template #activator="{ props: p }">
              <v-btn v-bind="p" :icon="a.icon" variant="text" size="small" :title="$t(a.title)" :aria-label="`${$t(a.title)}: ${realName(c)}`" />
            </template>
            <v-list density="compact" rounded="lg">
              <v-list-item
                v-for="(v, i) in a.values" :key="i" :href="a.href(v.value)" :title="v.value" :subtitle="typeLabel(v.type, a.phone)"
              />
            </v-list>
          </v-menu>
        </template>
      </div>
    </div>
  </div>
</template>

<style scoped>
.contact { min-height: 40px; }
.name-link { color: inherit; text-decoration: none; min-width: 0; }
.name-link:hover span { text-decoration: underline; }
</style>
