import React, { useState } from 'react';
import { Icon } from './Icons';

interface PasswordInputProps extends Omit<React.InputHTMLAttributes<HTMLInputElement>, 'type'> {
    id: string;
}

export function PasswordInput({ id, ...rest }: PasswordInputProps) {
    const [visible, setVisible] = useState(false);

    return (
        <div className="pass-wrap">
            <input id={id} type={visible ? 'text' : 'password'} {...rest} />
            <button
                type="button"
                className="pass-toggle"
                onClick={() => setVisible((prev) => !prev)}
                aria-label={visible ? 'Hide password' : 'Show password'}
                aria-pressed={visible}
            >
                <Icon name={visible ? 'eye-off' : 'eye'} />
            </button>
        </div>
    );
}
