// register-commands.js
// Run this once after deploying your worker to register Discord slash commands

const DISCORD_BOT_TOKEN = '';
const APPLICATION_ID = '';
const GUILD_ID = '';

const commands = [
  {
    name: 'ask',
    description: 'Ask the AI a question',
    options: [
      {
        type: 3, // STRING type
        name: 'question',
        description: 'Your question for the AI',
        required: true
      }
    ]
  },
  {
    name: 'chat',
    description: 'Have a conversation with the AI',
    options: [
      {
        type: 3, // STRING type
        name: 'message',
        description: 'Your message to the AI',
        required: true
      },
      {
        type: 3, // STRING type
        name: 'personality',
        description: 'AI personality (friendly, professional, creative)',
        required: false
      }
    ]
  },
  {
    name: 'help',
    description: 'Show available commands'
  }
];

async function registerCommands() {
  try {
    const response = await fetch(
      `https://discord.com/api/v10/applications/${APPLICATION_ID}/guilds/${GUILD_ID}/commands`,
      {
        method: 'PUT',
        headers: {
          'Authorization': `Bot ${DISCORD_BOT_TOKEN}`,
          'Content-Type': 'application/json',
        },
        body: JSON.stringify(commands),
      }
    );

    if (response.ok) {
      console.log('Successfully registered Discord commands!');
    } else {
      const error = await response.text();
      console.error('Failed to register commands:', error);
    }
  } catch (error) {
    console.error('Error registering commands:', error);
  }
}

registerCommands();