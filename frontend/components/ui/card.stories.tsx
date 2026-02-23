import type { Meta, StoryObj } from '@storybook/react';
import { Card, CardHeader, CardFooter, CardTitle, CardDescription, CardContent } from './card';

const meta = {
  title: 'UI/Card',
  component: Card,
  tags: ['autodocs'],
  argTypes: {},
} satisfies Meta<typeof Card>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {
  render: (args) => (
    <Card className="w-[350px]" {...args}>
      <CardHeader>
        <CardTitle>Card Title</CardTitle>
        <CardDescription>This is a description of the card.</CardDescription>
      </CardHeader>
      <CardContent>
        <p>This is the main content area of the card. You can put anything here.</p>
      </CardContent>
      <CardFooter className="flex justify-between">
        <button className="px-4 py-2 text-sm border rounded-md">Cancel</button>
        <button className="px-4 py-2 text-sm bg-black text-white rounded-md">Deploy</button>
      </CardFooter>
    </Card>
  ),
};

export const Simple: Story = {
  render: (args) => (
    <Card className="w-[350px] p-6 text-center" {...args}>
      <p className="text-lg font-medium">A very simple content card.</p>
    </Card>
  ),
};
